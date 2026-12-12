//! Building: snapped placement with a live preview, validation, and real
//! collision (walls/closed doors/boxes block, foundations are walkable floors).
//! Structures are rendered as scaled cubes (original placeholder look).

use bevy::prelude::*;

use crate::inventory::Inventory;
use crate::items::{ItemKind, ItemStack};
use crate::player::{input::PlayerInput, Player, PlayerSet};
use crate::state::AppState;
use crate::survival::Toast;
use crate::ui::panels::PanelState;
use crate::viewmodel::ViewSwing;
use crate::world::terrain::{self, SEA_LEVEL};

/// Foundation / cell size in metres.
pub const GRID: f32 = 3.0;
const PLACE_REACH: f32 = 3.5;
const PLAYER_HEIGHT: f32 = 1.8;
/// Highest ledge the player steps onto without jumping.
const STEP: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureKind {
    Foundation,
    Wall,
    Door,
    StorageBox,
    Campfire,
}

impl StructureKind {
    pub fn id(self) -> u8 {
        match self {
            StructureKind::Foundation => 0,
            StructureKind::Wall => 1,
            StructureKind::Door => 2,
            StructureKind::StorageBox => 3,
            StructureKind::Campfire => 4,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(StructureKind::Foundation),
            1 => Some(StructureKind::Wall),
            2 => Some(StructureKind::Door),
            3 => Some(StructureKind::StorageBox),
            4 => Some(StructureKind::Campfire),
            _ => None,
        }
    }

    /// Full size (x, y, z) with quarter-turn 0.
    pub fn size(self) -> Vec3 {
        match self {
            StructureKind::Foundation => Vec3::new(3.0, 1.2, 3.0),
            StructureKind::Wall | StructureKind::Door => Vec3::new(3.0, 2.4, 0.2),
            StructureKind::StorageBox => Vec3::new(1.0, 0.8, 1.0),
            StructureKind::Campfire => Vec3::new(0.8, 0.4, 0.8),
        }
    }

    pub fn item(self) -> ItemKind {
        match self {
            StructureKind::Foundation => ItemKind::Foundation,
            StructureKind::Wall => ItemKind::Wall,
            StructureKind::Door => ItemKind::Door,
            StructureKind::StorageBox => ItemKind::StorageBox,
            StructureKind::Campfire => ItemKind::Campfire,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Structure {
    pub kind: StructureKind,
    /// Bottom-centre of the structure.
    pub base: Vec3,
    /// 0 = long axis along X, 1 = long axis along Z.
    pub quarter: u8,
    pub open: bool,
    pub storage: Vec<ItemStack>,
    pub entity: Entity,
}

impl Structure {
    /// XZ bounding box (min, max).
    pub fn extents(&self) -> (Vec2, Vec2) {
        let size = self.kind.size();
        let (hx, hz) = if self.quarter % 2 == 1 {
            (size.z * 0.5, size.x * 0.5)
        } else {
            (size.x * 0.5, size.z * 0.5)
        };
        let c = Vec2::new(self.base.x, self.base.z);
        (c - Vec2::new(hx, hz), c + Vec2::new(hx, hz))
    }

    pub fn top(&self) -> f32 {
        self.base.y + self.kind.size().y
    }
}

#[derive(Resource, Default)]
pub struct Structures {
    pub list: Vec<Structure>,
}

#[derive(Component)]
pub struct StructureVisual;

#[derive(Component)]
struct BuildPreview;

#[derive(Resource)]
pub struct BuildAssets {
    cube: Handle<Mesh>,
    ok: Handle<StandardMaterial>,
    bad: Handle<StandardMaterial>,
    foundation: Handle<StandardMaterial>,
    wall: Handle<StandardMaterial>,
    door: Handle<StandardMaterial>,
    storage: Handle<StandardMaterial>,
    campfire: Handle<StandardMaterial>,
}

impl BuildAssets {
    fn material(&self, kind: StructureKind) -> Handle<StandardMaterial> {
        match kind {
            StructureKind::Foundation => self.foundation.clone(),
            StructureKind::Wall => self.wall.clone(),
            StructureKind::Door => self.door.clone(),
            StructureKind::StorageBox => self.storage.clone(),
            StructureKind::Campfire => self.campfire.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub kind: StructureKind,
    pub base: Vec3,
    pub quarter: u8,
    pub valid: bool,
    pub reason: &'static str,
}

#[derive(Resource, Default)]
pub struct CurrentPlacement(pub Option<Placement>);

pub fn structure_transform(kind: StructureKind, base: Vec3, quarter: u8, open: bool) -> Transform {
    let size = kind.size();
    let (mut sx, mut sz) = if quarter % 2 == 1 {
        (size.z, size.x)
    } else {
        (size.x, size.z)
    };
    let mut center = base + Vec3::Y * size.y * 0.5;
    if open && kind == StructureKind::Door {
        // An open door slides to one end of its doorway.
        if quarter % 2 == 1 {
            center.z += 1.3;
            sz = 0.4;
        } else {
            center.x += 1.3;
            sx = 0.4;
        }
    }
    Transform {
        translation: center,
        scale: Vec3::new(sx, size.y, sz),
        ..default()
    }
}

pub fn spawn_structure(
    commands: &mut Commands,
    assets: &BuildAssets,
    kind: StructureKind,
    base: Vec3,
    quarter: u8,
    open: bool,
) -> Entity {
    commands
        .spawn((
            Mesh3d(assets.cube.clone()),
            MeshMaterial3d(assets.material(kind)),
            structure_transform(kind, base, quarter, open),
            StructureVisual,
        ))
        .id()
}

fn foundation_at(structures: &Structures, x: f32, z: f32) -> Option<&Structure> {
    structures.list.iter().find(|s| {
        s.kind == StructureKind::Foundation
            && (x - s.base.x).abs() <= GRID * 0.5
            && (z - s.base.z).abs() <= GRID * 0.5
    })
}

pub fn compute_placement(
    kind: StructureKind,
    feet: Vec3,
    facing: Vec3,
    structures: &Structures,
) -> Placement {
    let tx = feet.x + facing.x * PLACE_REACH;
    let tz = feet.z + facing.z * PLACE_REACH;
    let cell = |v: f32| ((v / GRID).floor() + 0.5) * GRID;
    let (cx, cz) = (cell(tx), cell(tz));

    match kind {
        StructureKind::Foundation => {
            let offsets = [
                (-1.5_f32, -1.5_f32),
                (1.5, -1.5),
                (-1.5, 1.5),
                (1.5, 1.5),
                (0.0, 0.0),
            ];
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for (dx, dz) in offsets {
                let h = terrain::ground_height(cx + dx, cz + dz);
                lo = lo.min(h);
                hi = hi.max(h);
            }
            let base = Vec3::new(cx, hi - kind.size().y, cz);
            let exists = structures.list.iter().any(|s| {
                s.kind == StructureKind::Foundation
                    && (s.base.x - cx).abs() < 0.1
                    && (s.base.z - cz).abs() < 0.1
            });
            let (valid, reason) = if lo < SEA_LEVEL + 0.3 {
                (false, "Too close to water")
            } else if hi - lo > 1.0 {
                (false, "Ground too steep")
            } else if exists {
                (false, "Already built here")
            } else {
                (true, "")
            };
            Placement {
                kind,
                base,
                quarter: 0,
                valid,
                reason,
            }
        }
        StructureKind::Wall | StructureKind::Door => {
            let dx = tx - cx;
            let dz = tz - cz;
            let (px, pz, quarter) = if dx.abs() > dz.abs() {
                (cx + dx.signum() * GRID * 0.5, cz, 1_u8)
            } else {
                (cx, cz + dz.signum() * GRID * 0.5, 0_u8)
            };
            match foundation_at(structures, cx, cz) {
                None => Placement {
                    kind,
                    base: Vec3::new(px, terrain::ground_height(px, pz), pz),
                    quarter,
                    valid: false,
                    reason: "Needs a foundation",
                },
                Some(f) => {
                    let used = structures.list.iter().any(|s| {
                        matches!(s.kind, StructureKind::Wall | StructureKind::Door)
                            && (s.base.x - px).abs() < 0.3
                            && (s.base.z - pz).abs() < 0.3
                    });
                    Placement {
                        kind,
                        base: Vec3::new(px, f.top(), pz),
                        quarter,
                        valid: !used,
                        reason: if used { "Edge already used" } else { "" },
                    }
                }
            }
        }
        StructureKind::StorageBox | StructureKind::Campfire => {
            let ground = terrain::ground_height(tx, tz);
            let y = foundation_at(structures, tx, tz)
                .map(|f| f.top())
                .unwrap_or(ground);
            let half = kind.size() * 0.5;
            let mut valid = ground > SEA_LEVEL + 0.2;
            let mut reason = if valid { "" } else { "Too close to water" };
            for s in &structures.list {
                if s.kind == StructureKind::Foundation {
                    continue;
                }
                let (min, max) = s.extents();
                if tx + half.x > min.x
                    && tx - half.x < max.x
                    && tz + half.z > min.y
                    && tz - half.z < max.y
                {
                    valid = false;
                    reason = "Blocked";
                }
            }
            Placement {
                kind,
                base: Vec3::new(tx, y, tz),
                quarter: 0,
                valid,
                reason,
            }
        }
    }
}

fn push_circle_from_aabb(p: Vec2, r: f32, min: Vec2, max: Vec2) -> Vec2 {
    let closest = p.clamp(min, max);
    let d = p - closest;
    let dist = d.length();
    if dist >= r {
        return p;
    }
    if dist > 1e-5 {
        return closest + d / dist * r;
    }
    // Centre is inside the box: leave through the nearest face.
    let to_min = p - min;
    let to_max = max - p;
    let m = to_min.x.min(to_min.y).min(to_max.x).min(to_max.y);
    if m == to_min.x {
        Vec2::new(min.x - r, p.y)
    } else if m == to_max.x {
        Vec2::new(max.x + r, p.y)
    } else if m == to_min.y {
        Vec2::new(p.x, min.y - r)
    } else {
        Vec2::new(p.x, max.y + r)
    }
}

/// Keeps a standing player (circle `radius` at `feet`) out of solid structures.
pub fn push_out_of_structures(structures: &Structures, feet: Vec3, radius: f32) -> Vec3 {
    let mut pos = feet;
    for s in &structures.list {
        let blocks = match s.kind {
            StructureKind::Foundation => pos.y < s.top() - STEP,
            StructureKind::Door => !s.open,
            _ => true,
        };
        if !blocks || pos.y >= s.top() || pos.y + PLAYER_HEIGHT <= s.base.y {
            continue;
        }
        let (min, max) = s.extents();
        let p = push_circle_from_aabb(Vec2::new(pos.x, pos.z), radius, min, max);
        pos.x = p.x;
        pos.z = p.y;
    }
    pos
}

/// Top of a foundation the player can stand on at `(x, z)`, if any.
pub fn floor_height(structures: &Structures, x: f32, z: f32, feet_y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for s in &structures.list {
        if s.kind != StructureKind::Foundation {
            continue;
        }
        let (min, max) = s.extents();
        if x >= min.x && x <= max.x && z >= min.y && z <= max.y && feet_y >= s.top() - STEP {
            best = Some(best.map_or(s.top(), |b: f32| b.max(s.top())));
        }
    }
    best
}

/// Index of the closest door or storage box in front of the player.
pub fn nearest_interactable(structures: &Structures, feet: Vec3, facing: Vec3) -> Option<usize> {
    let p = Vec2::new(feet.x, feet.z);
    let mut best: Option<(f32, usize)> = None;
    for (i, s) in structures.list.iter().enumerate() {
        if !matches!(s.kind, StructureKind::Door | StructureKind::StorageBox) {
            continue;
        }
        let (min, max) = s.extents();
        let closest = p.clamp(min, max);
        let d = closest - p;
        let dist = d.length();
        if dist > 2.0 {
            continue;
        }
        if dist > 0.4 && d.normalize().dot(Vec2::new(facing.x, facing.z)) < 0.3 {
            continue;
        }
        if best.map_or(true, |(b, _)| dist < b) {
            best = Some((dist, i));
        }
    }
    best.map(|(_, i)| i)
}

fn setup_build_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut wood = |r: f32, g: f32, b: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 1.0,
            ..default()
        })
    };
    let foundation = wood(0.50, 0.36, 0.20);
    let wall = wood(0.58, 0.42, 0.24);
    let door = wood(0.40, 0.26, 0.14);
    let storage = wood(0.62, 0.45, 0.22);
    let campfire = wood(0.35, 0.18, 0.08);
    let ghost = |c: Color, materials: &mut Assets<StandardMaterial>| {
        materials.add(StandardMaterial {
            base_color: c,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })
    };
    let ok = ghost(Color::srgba(0.2, 0.9, 0.2, 0.45), &mut materials);
    let bad = ghost(Color::srgba(0.9, 0.2, 0.2, 0.45), &mut materials);
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(ok.clone()),
        Transform::default(),
        Visibility::Hidden,
        BuildPreview,
    ));
    commands.insert_resource(BuildAssets {
        cube,
        ok,
        bad,
        foundation,
        wall,
        door,
        storage,
        campfire,
    });
}

#[allow(clippy::type_complexity)]
fn update_preview(
    assets: Res<BuildAssets>,
    inventory: Res<Inventory>,
    structures: Res<Structures>,
    panel: Res<PanelState>,
    player: Query<&Player>,
    mut current: ResMut<CurrentPlacement>,
    mut preview: Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<BuildPreview>,
    >,
) {
    let Ok((mut tf, mut vis, mut mat)) = preview.single_mut() else {
        return;
    };
    current.0 = None;

    let kind = inventory.selected_kind().and_then(|k| k.structure());
    let usable = !panel.open && inventory.count(ItemKind::BuildingHammer) > 0;
    let (Some(kind), true, Ok(p)) = (kind, usable, player.single()) else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        return;
    };

    let facing = Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos());
    let placement = compute_placement(kind, p.feet, facing, &structures);
    *tf = structure_transform(kind, placement.base, placement.quarter, false);
    let wanted = if placement.valid {
        &assets.ok
    } else {
        &assets.bad
    };
    if mat.0 != *wanted {
        mat.0 = wanted.clone();
    }
    *vis = Visibility::Visible;
    current.0 = Some(placement);
}

#[allow(clippy::too_many_arguments)]
fn place_structure(
    time: Res<Time>,
    input: Res<PlayerInput>,
    panel: Res<PanelState>,
    current: Res<CurrentPlacement>,
    assets: Res<BuildAssets>,
    mut commands: Commands,
    mut inventory: ResMut<Inventory>,
    mut structures: ResMut<Structures>,
    mut toast: ResMut<Toast>,
    mut swing: ResMut<ViewSwing>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    if panel.open || !input.place || *cooldown > 0.0 {
        return;
    }
    *cooldown = 0.4;
    let Some(placement) = current.0 else {
        toast.show("Carry a Building Hammer and select a building item");
        return;
    };
    if !placement.valid {
        toast.show(placement.reason);
        return;
    }
    if !inventory.consume_selected() {
        return;
    }
    let entity = spawn_structure(
        &mut commands,
        &assets,
        placement.kind,
        placement.base,
        placement.quarter,
        false,
    );
    structures.list.push(Structure {
        kind: placement.kind,
        base: placement.base,
        quarter: placement.quarter,
        open: false,
        storage: Vec::new(),
        entity,
    });
    swing.requested = true;
    toast.show(format!("Placed {}", placement.kind.item().name()));
}

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Structures>()
            .init_resource::<CurrentPlacement>()
            .add_systems(Startup, setup_build_assets)
            .add_systems(
                Update,
                (update_preview, place_structure)
                    .chain()
                    .after(PlayerSet::Movement)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_is_pushed_out_of_box() {
        let min = Vec2::new(-1.0, -1.0);
        let max = Vec2::new(1.0, 1.0);
        let out = push_circle_from_aabb(Vec2::new(1.1, 0.0), 0.35, min, max);
        assert!((out.x - 1.35).abs() < 1e-4);
        let inside = push_circle_from_aabb(Vec2::new(0.9, 0.0), 0.35, min, max);
        assert!(inside.x >= 1.35 - 1e-4);
    }
}

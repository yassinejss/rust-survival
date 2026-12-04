//! First-person arms, hands and held tools.
//!
//! The arms are built in code from a joint hierarchy (forearm, sleeve, palm,
//! 4 fingers x 3 joints, thumb x 2 joints per hand) parented to the camera, and
//! animated procedurally: idle breathing, walk/run bob, jump/landing, look sway,
//! equip/unequip, swing/thrust, and per-tool grip poses (two-handed for axe,
//! pickaxe and spear). It is NOT a skinned mesh from a modelling tool: every
//! part is a stretched cube/cylinder, so it is low-poly and stylised.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::inventory::Inventory;
use crate::items::ItemKind;
use crate::player::{input::PlayerInput, Player, PlayerSet};
use crate::state::{game_not_started, AppState};

const SWING_SECONDS: f32 = 0.5;
const EQUIP_SECONDS: f32 = 0.16;

#[derive(Component)]
pub(crate) struct ViewRoot;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

#[derive(Component)]
struct ArmRoot(Side);

#[derive(Component)]
struct HeldItem;

#[derive(Component)]
struct Finger {
    side: Side,
    /// 0..=3 = index..little, 4 = thumb.
    finger: usize,
    joint: usize,
}

/// Set to true to play the swing/use animation once.
#[derive(Resource, Default)]
pub struct ViewSwing {
    pub requested: bool,
}

#[derive(Resource)]
pub(crate) struct ViewAssets {
    cube: Handle<Mesh>,
    cyl: Handle<Mesh>,
    sphere: Handle<Mesh>,
    skin: Handle<StandardMaterial>,
    sleeve: Handle<StandardMaterial>,
    cuff: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    stone_light: Handle<StandardMaterial>,
    metal: Handle<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    flame: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub(crate) struct ViewState {
    displayed: Option<ItemKind>,
    /// 0 = raised, 1 = fully lowered (during an item switch).
    lowered: f32,
    /// < 0 = not swinging, otherwise progress 0..1.
    pub(crate) swing: f32,
    bob_phase: f32,
    bob_amp: f32,
    sprint: f32,
    landing: f32,
    sway: Vec2,
    prev_vy: f32,
    prev_grounded: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            displayed: None,
            lowered: 0.0,
            swing: -1.0,
            bob_phase: 0.0,
            bob_amp: 0.0,
            sprint: 0.0,
            landing: 0.0,
            sway: Vec2::ZERO,
            prev_vy: 0.0,
            prev_grounded: true,
        }
    }
}

pub struct ViewmodelPlugin;

impl Plugin for ViewmodelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ViewSwing>()
            .add_systems(
                OnEnter(AppState::Playing),
                spawn_viewmodel.run_if(game_not_started),
            )
            .add_systems(
                Update,
                (update_viewmodel, apply_arms, apply_fingers)
                    .chain()
                    .after(PlayerSet::Movement)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

// ---------------------------------------------------------------- building

fn part(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    pos: Vec3,
    rot: Quat,
    scale: Vec3,
) -> Entity {
    commands
        .spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: pos,
                rotation: rot,
                scale,
            },
        ))
        .id()
}

fn finger_lengths(finger: usize) -> &'static [f32] {
    match finger {
        0 => &[0.038, 0.026, 0.020],
        1 => &[0.042, 0.028, 0.021],
        2 => &[0.038, 0.026, 0.020],
        3 => &[0.030, 0.020, 0.017],
        _ => &[0.036, 0.030],
    }
}

fn finger_base_rotation(side: Side, finger: usize, joint: usize) -> Quat {
    if finger == 4 && joint == 0 {
        let sgn = if side == Side::Right { 1.0 } else { -1.0 };
        Quat::from_rotation_y(sgn * 0.5)
    } else {
        Quat::IDENTITY
    }
}

/// Curl in radians for a joint.
fn curl(finger: usize, joint: usize, grip: bool) -> f32 {
    if finger == 4 {
        let (relaxed, gripped) = ([0.15, 0.20], [0.35, 0.50]);
        return if grip { gripped[joint.min(1)] } else { relaxed[joint.min(1)] };
    }
    let (relaxed, gripped) = ([0.25, 0.35, 0.25], [1.15, 1.35, 0.95]);
    let j = joint.min(2);
    if grip {
        gripped[j] + finger as f32 * 0.04
    } else {
        relaxed[j] + finger as f32 * 0.06
    }
}

fn spawn_arm(commands: &mut Commands, a: &ViewAssets, side: Side) -> Entity {
    let sgn = if side == Side::Right { 1.0 } else { -1.0 };
    let arm = commands
        .spawn((Transform::default(), Visibility::default(), ArmRoot(side)))
        .id();
    let along_z = Quat::from_rotation_x(FRAC_PI_2);

    // Bare forearm, cuff and sleeve extend backwards (+Z) from the wrist.
    let forearm = part(commands, &a.cyl, &a.skin, Vec3::new(0.0, 0.0, 0.085), along_z, Vec3::new(0.062, 0.17, 0.062));
    let cuff = part(commands, &a.cyl, &a.cuff, Vec3::new(0.0, 0.0, 0.16), along_z, Vec3::new(0.098, 0.035, 0.098));
    let sleeve = part(commands, &a.cyl, &a.sleeve, Vec3::new(0.0, 0.0, 0.40), along_z, Vec3::new(0.090, 0.46, 0.090));
    // Palm and a small wrist block.
    let palm = part(commands, &a.cube, &a.skin, Vec3::new(0.0, 0.0, -0.045), Quat::IDENTITY, Vec3::new(0.085, 0.030, 0.090));
    for e in [forearm, cuff, sleeve, palm] {
        commands.entity(arm).add_child(e);
    }

    // Four fingers (index..little) with three joints each.
    let xs = [-0.030_f32, -0.010, 0.010, 0.030];
    for (finger, x) in xs.iter().enumerate() {
        let mut parent = arm;
        let mut z = -0.09;
        for (joint, len) in finger_lengths(finger).iter().enumerate() {
            let node = commands
                .spawn((
                    Transform {
                        translation: Vec3::new(if joint == 0 { sgn * x } else { 0.0 }, 0.0, z),
                        rotation: finger_base_rotation(side, finger, joint),
                        scale: Vec3::ONE,
                    },
                    Visibility::default(),
                    Finger { side, finger, joint },
                ))
                .id();
            commands.entity(parent).add_child(node);
            let seg = part(
                commands,
                &a.cube,
                &a.skin,
                Vec3::new(0.0, 0.0, -len * 0.5),
                Quat::IDENTITY,
                Vec3::new(0.017, 0.016, *len),
            );
            commands.entity(node).add_child(seg);
            parent = node;
            z = -len;
        }
    }

    // Thumb: two joints, rooted on the inner side of the palm.
    let mut parent = arm;
    let mut z = -0.025;
    for (joint, len) in finger_lengths(4).iter().enumerate() {
        let node = commands
            .spawn((
                Transform {
                    translation: Vec3::new(if joint == 0 { -sgn * 0.044 } else { 0.0 }, 0.0, z),
                    rotation: finger_base_rotation(side, 4, joint),
                    scale: Vec3::ONE,
                },
                Visibility::default(),
                Finger { side, finger: 4, joint },
            ))
            .id();
        commands.entity(parent).add_child(node);
        let seg = part(
            commands,
            &a.cube,
            &a.skin,
            Vec3::new(0.0, 0.0, -len * 0.5),
            Quat::IDENTITY,
            Vec3::new(0.020, 0.018, *len),
        );
        commands.entity(node).add_child(seg);
        parent = node;
        z = -len;
    }
    arm
}

/// Tool models: origin = where the right hand grips, handle along +Y,
/// striking head in the Y/Z plane (blade/pick tip towards -Z).
pub(crate) fn spawn_tool_model(commands: &mut Commands, a: &ViewAssets, holder: Entity, kind: ItemKind) {
    let mut parts: Vec<Entity> = Vec::new();
    let q = Quat::IDENTITY;
    let cylinder = |commands: &mut Commands, mat: &Handle<StandardMaterial>, y0: f32, y1: f32, d: f32| {
        part(commands, &a.cyl, mat, Vec3::new(0.0, (y0 + y1) * 0.5, 0.0), q, Vec3::new(d, y1 - y0, d))
    };
    match kind {
        ItemKind::StoneHatchet => {
            parts.push(cylinder(commands, &a.wood, -0.28, 0.32, 0.032));
            parts.push(part(commands, &a.cube, &a.stone, Vec3::new(0.0, 0.27, -0.06), q, Vec3::new(0.040, 0.095, 0.130)));
            parts.push(part(commands, &a.cube, &a.stone_light, Vec3::new(0.0, 0.27, -0.135), q, Vec3::new(0.012, 0.125, 0.022)));
            parts.push(part(commands, &a.cube, &a.cloth, Vec3::new(0.0, 0.22, 0.0), q, Vec3::new(0.046, 0.04, 0.046)));
        }
        ItemKind::StonePickaxe => {
            parts.push(cylinder(commands, &a.wood, -0.28, 0.32, 0.032));
            parts.push(part(commands, &a.cube, &a.stone, Vec3::new(0.0, 0.30, 0.0), q, Vec3::new(0.036, 0.046, 0.30)));
            parts.push(part(commands, &a.cube, &a.stone_light, Vec3::new(0.0, 0.285, -0.17), Quat::from_rotation_x(0.45), Vec3::new(0.028, 0.034, 0.10)));
            parts.push(part(commands, &a.cube, &a.stone_light, Vec3::new(0.0, 0.285, 0.17), Quat::from_rotation_x(-0.45), Vec3::new(0.028, 0.034, 0.10)));
            parts.push(part(commands, &a.cube, &a.cloth, Vec3::new(0.0, 0.25, 0.0), q, Vec3::new(0.046, 0.04, 0.046)));
        }
        ItemKind::WoodenSpear => {
            parts.push(cylinder(commands, &a.wood, -0.35, 1.0, 0.030));
            parts.push(part(commands, &a.cube, &a.stone, Vec3::new(0.0, 1.07, 0.0), q, Vec3::new(0.045, 0.14, 0.012)));
            parts.push(part(commands, &a.cube, &a.stone_light, Vec3::new(0.0, 1.17, 0.0), q, Vec3::new(0.022, 0.07, 0.010)));
            parts.push(part(commands, &a.cube, &a.cloth, Vec3::new(0.0, 0.99, 0.0), q, Vec3::new(0.042, 0.035, 0.042)));
        }
        ItemKind::BuildingHammer => {
            parts.push(cylinder(commands, &a.wood, -0.20, 0.25, 0.032));
            parts.push(part(commands, &a.cube, &a.metal, Vec3::new(0.0, 0.27, 0.0), q, Vec3::new(0.060, 0.070, 0.170)));
        }
        ItemKind::Torch => {
            parts.push(cylinder(commands, &a.wood, -0.12, 0.28, 0.040));
            parts.push(part(commands, &a.cube, &a.cloth, Vec3::new(0.0, 0.31, 0.0), q, Vec3::new(0.065, 0.090, 0.065)));
            parts.push(part(commands, &a.sphere, &a.flame, Vec3::new(0.0, 0.41, 0.0), q, Vec3::new(0.075, 0.120, 0.075)));
            let light = commands
                .spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.62, 0.25),
                        intensity: 120_000.0,
                        range: 12.0,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.48, -0.05),
                ))
                .id();
            parts.push(light);
        }
        _ => {}
    }
    for p in parts {
        commands.entity(holder).add_child(p);
    }
}

fn spawn_viewmodel(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    camera: Query<Entity, With<Camera3d>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let mut mat = |r: f32, g: f32, b: f32, rough: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: rough,
            reflectance: 0.1,
            ..default()
        })
    };
    let assets = ViewAssets {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        skin: mat(0.87, 0.68, 0.54, 0.8),
        sleeve: mat(0.26, 0.30, 0.22, 1.0),
        cuff: mat(0.18, 0.20, 0.15, 1.0),
        wood: mat(0.42, 0.28, 0.14, 0.95),
        stone: mat(0.45, 0.45, 0.47, 1.0),
        stone_light: mat(0.68, 0.68, 0.70, 0.8),
        metal: mat(0.50, 0.50, 0.55, 0.5),
        cloth: mat(0.62, 0.55, 0.40, 1.0),
        flame: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.55, 0.12),
            emissive: LinearRgba::new(6.0, 2.4, 0.4, 1.0),
            unlit: true,
            ..default()
        }),
    };

    let root = commands
        .spawn((Transform::default(), Visibility::default(), ViewRoot))
        .id();
    commands.entity(camera).add_child(root);

    let right = spawn_arm(&mut commands, &assets, Side::Right);
    let left = spawn_arm(&mut commands, &assets, Side::Left);
    commands.entity(root).add_child(right);
    commands.entity(root).add_child(left);

    let holder = commands
        .spawn((Transform::default(), Visibility::default(), HeldItem))
        .id();
    commands.entity(right).add_child(holder);

    commands.insert_resource(assets);
    commands.insert_resource(ViewState::default());
}

// -------------------------------------------------------------- animation

/// Only these items have a held model; everything else leaves the hands empty.
pub(crate) fn visual_kind(kind: Option<ItemKind>) -> Option<ItemKind> {
    match kind {
        Some(
            k @ (ItemKind::StoneHatchet
            | ItemKind::StonePickaxe
            | ItemKind::WoodenSpear
            | ItemKind::BuildingHammer
            | ItemKind::Torch),
        ) => Some(k),
        _ => None,
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// (extra pitch of the whole viewmodel, extra offset) for swing progress `t`.
pub(crate) fn swing_offsets(t: f32, kind: Option<ItemKind>) -> (f32, Vec3) {
    if kind == Some(ItemKind::WoodenSpear) {
        // Pull back, thrust forward, recover.
        let z = if t < 0.3 {
            0.12 * smooth(t / 0.3)
        } else if t < 0.5 {
            0.12 - 0.34 * smooth((t - 0.3) / 0.2)
        } else {
            -0.22 * (1.0 - smooth((t - 0.5) / 0.5))
        };
        return (0.0, Vec3::new(0.0, 0.0, z));
    }
    let scale = if kind.is_some() { 1.0 } else { 0.5 };
    let (pitch, z) = if t < 0.3 {
        (0.55 * smooth(t / 0.3), 0.05 * smooth(t / 0.3))
    } else if t < 0.55 {
        let u = (t - 0.3) / 0.25;
        (0.55 - 1.15 * u * u, 0.05 - 0.13 * u)
    } else {
        let v = smooth((t - 0.55) / 0.45);
        (-0.60 * (1.0 - v), -0.08 * (1.0 - v))
    };
    (pitch * scale, Vec3::new(0.0, 0.0, z * scale))
}

#[allow(clippy::too_many_arguments)]
fn update_viewmodel(
    time: Res<Time>,
    input: Res<PlayerInput>,
    inventory: Res<Inventory>,
    mut request: ResMut<ViewSwing>,
    mut state: ResMut<ViewState>,
    assets: Res<ViewAssets>,
    player: Query<&Player>,
    mut root: Query<&mut Transform, With<ViewRoot>>,
    holder: Query<Entity, With<HeldItem>>,
    mut commands: Commands,
) {
    let (Ok(p), Ok(mut root_tf)) = (player.single(), root.single_mut()) else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();

    // Equip / unequip: lower, swap the model, raise.
    let wanted = visual_kind(inventory.selected_kind());
    if wanted != state.displayed {
        state.lowered += dt / EQUIP_SECONDS;
        if state.lowered >= 1.0 {
            state.lowered = 1.0;
            if let Ok(holder) = holder.single() {
                commands.entity(holder).despawn_related::<Children>();
                if let Some(kind) = wanted {
                    spawn_tool_model(&mut commands, &assets, holder, kind);
                }
            }
            state.displayed = wanted;
        }
    } else {
        state.lowered = (state.lowered - dt / EQUIP_SECONDS).max(0.0);
    }

    // Swing.
    if request.requested {
        request.requested = false;
        if state.swing < 0.0 && state.lowered < 0.3 {
            state.swing = 0.0;
        }
    }
    let mut swing_pitch = 0.0;
    let mut swing_offset = Vec3::ZERO;
    if state.swing >= 0.0 {
        state.swing += dt / SWING_SECONDS;
        if state.swing >= 1.0 {
            state.swing = -1.0;
        } else {
            (swing_pitch, swing_offset) = swing_offsets(state.swing, state.displayed);
        }
    }

    // Walk / run bob.
    let moving = input.move_axis.length() > 0.1 && p.grounded;
    let sprinting = moving && input.sprint && input.move_axis.y > 0.1 && !input.crouch;
    let speed = if !moving {
        0.0
    } else if sprinting {
        7.0
    } else if input.crouch {
        2.0
    } else {
        4.2
    };
    let amp_target = if sprinting {
        0.020
    } else if moving {
        0.011
    } else {
        0.0
    };
    let k = 1.0 - (-8.0 * dt).exp();
    state.bob_amp += (amp_target - state.bob_amp) * k;
    state.bob_phase += dt * speed * 1.7;
    let sprint_target = if sprinting { 1.0 } else { 0.0 };
    state.sprint += (sprint_target - state.sprint) * k;
    let bob = Vec3::new(
        state.bob_phase.cos() * state.bob_amp * 0.6,
        ((state.bob_phase * 2.0).sin().abs() - 0.5) * state.bob_amp,
        0.0,
    );

    // Idle breathing.
    let idle = Vec3::new((t * 0.9).sin() * 0.002, (t * 1.7).sin() * 0.003, 0.0);

    // Look sway (hands lag behind the camera).
    state.sway += Vec2::new(-input.look_delta.x, input.look_delta.y) * 0.0006;
    state.sway = state.sway.clamp(Vec2::splat(-0.06), Vec2::splat(0.06));
    state.sway *= (-7.0 * dt).exp();
    let sway = Vec3::new(state.sway.x, state.sway.y, 0.0);

    // Jump / fall lag and landing dip.
    let vy = p.velocity.y;
    if p.grounded && !state.prev_grounded && state.prev_vy < -3.0 {
        state.landing = (-state.prev_vy * 0.012).clamp(0.0, 0.12);
    }
    state.prev_vy = vy;
    state.prev_grounded = p.grounded;
    state.landing *= (-9.0 * dt).exp();
    let air = (-vy * 0.004).clamp(-0.05, 0.05);

    let equip = Vec3::new(0.0, -0.38 * smooth(state.lowered), 0.0);
    let sprint_pose = Vec3::new(0.02 * state.sprint, -0.04 * state.sprint, 0.0);

    root_tf.translation =
        bob + idle + sway + swing_offset + equip + sprint_pose + Vec3::new(0.0, air - state.landing, 0.0);
    root_tf.rotation = Quat::from_rotation_x(swing_pitch - 0.18 * state.sprint)
        * Quat::from_rotation_z(sway.x * 1.5);
}

struct Pose {
    right: (Vec3, Quat),
    left: (Vec3, Quat),
    item: (Vec3, Quat),
    right_grip: bool,
    left_grip: bool,
}

fn compute_pose(item: Option<ItemKind>) -> Pose {
    let right_pos = Vec3::new(0.21, -0.20, -0.50);
    let left_rest = (
        Vec3::new(-0.21, -0.22, -0.50),
        Quat::from_rotation_x(0.35) * Quat::from_rotation_z(0.25),
    );
    let Some(kind) = item else {
        return Pose {
            right: (right_pos, Quat::from_rotation_x(0.35) * Quat::from_rotation_z(-0.25)),
            left: left_rest,
            item: (Vec3::ZERO, Quat::IDENTITY),
            right_grip: false,
            left_grip: false,
        };
    };

    // Forward lean of the tool and how low the left hand grips (if two-handed).
    let (tilt, left_grip_y): (f32, Option<f32>) = match kind {
        ItemKind::StoneHatchet => (0.45, Some(-0.17)),
        ItemKind::StonePickaxe => (0.45, Some(-0.17)),
        ItemKind::WoodenSpear => (1.00, Some(-0.24)),
        ItemKind::BuildingHammer => (0.40, None),
        _ => (0.25, None), // torch
    };

    let right_rot = Quat::from_rotation_x(0.35) * Quat::from_rotation_z(-FRAC_PI_2);
    let item_pos = Vec3::new(0.0, -0.035, -0.05); // under the palm, in hand space
    let item_world = Quat::from_rotation_x(-tilt);
    let item_local = right_rot.inverse() * item_world;

    let left = match left_grip_y {
        Some(g) => {
            let left_rot = Quat::from_rotation_x(0.35) * Quat::from_rotation_z(FRAC_PI_2);
            let origin = right_pos + right_rot * item_pos;
            let handle_point = origin + item_world * Vec3::new(0.0, g, 0.0);
            (handle_point - left_rot * item_pos, left_rot)
        }
        None => left_rest,
    };

    Pose {
        right: (right_pos, right_rot),
        left,
        item: (item_pos, item_local),
        right_grip: true,
        left_grip: left_grip_y.is_some(),
    }
}

fn apply_arms(
    time: Res<Time>,
    state: Res<ViewState>,
    mut arms: Query<(&mut Transform, &ArmRoot), Without<HeldItem>>,
    mut held: Query<&mut Transform, With<HeldItem>>,
) {
    let pose = compute_pose(state.displayed);
    let k = 1.0 - (-14.0 * time.delta_secs().min(0.05)).exp();
    for (mut tf, arm) in &mut arms {
        let (pos, rot) = match arm.0 {
            Side::Right => pose.right,
            Side::Left => pose.left,
        };
        tf.translation = tf.translation.lerp(pos, k);
        tf.rotation = tf.rotation.slerp(rot, k);
    }
    for mut tf in &mut held {
        tf.translation = pose.item.0;
        tf.rotation = pose.item.1;
    }
}

fn apply_fingers(
    time: Res<Time>,
    state: Res<ViewState>,
    mut fingers: Query<(&mut Transform, &Finger)>,
) {
    let pose = compute_pose(state.displayed);
    let k = 1.0 - (-16.0 * time.delta_secs().min(0.05)).exp();
    for (mut tf, f) in &mut fingers {
        let grip = match f.side {
            Side::Right => pose.right_grip,
            Side::Left => pose.left_grip,
        };
        let target = finger_base_rotation(f.side, f.finger, f.joint)
            * Quat::from_rotation_x(-curl(f.finger, f.joint, grip));
        tf.rotation = tf.rotation.slerp(target, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_handed_pose_places_left_hand_near_handle() {
        let pose = compute_pose(Some(ItemKind::StoneHatchet));
        let right = pose.right.0;
        let left = pose.left.0;
        // Left hand is on the other side of the handle, within arm's reach.
        assert!(left.x < right.x);
        assert!((left - right).length() < 0.5);
    }

    #[test]
    fn swing_returns_to_rest() {
        let (pitch, offset) = swing_offsets(0.999, Some(ItemKind::StoneHatchet));
        assert!(pitch.abs() < 0.05 && offset.length() < 0.05);
    }
}

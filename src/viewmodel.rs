//! First-person arms, hands and held tools.
//!
//! A skinned CC0 survivor arm rig is parented to the camera and animated from
//! its glTF clips. Held tools use licensed glTF scenes where available.

use std::{f32::consts::PI, time::Duration};

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;

use crate::character::CharacterAnimationTarget;
use crate::inventory::Inventory;
use crate::items::ItemKind;
use crate::player::{input::PlayerInput, Player, PlayerSet};
use crate::state::{game_not_started, AppState};

const SWING_SECONDS: f32 = 0.5;
const EQUIP_SECONDS: f32 = 0.16;

#[derive(Component)]
pub(crate) struct ViewRoot;

#[derive(Component)]
struct HeldItem;

#[derive(Component)]
pub(crate) struct ViewAnimationTarget;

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
    wood: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    stone_light: Handle<StandardMaterial>,
    metal: Handle<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    flame: Handle<StandardMaterial>,
    axe_scene: Handle<Scene>,
    spear_scene: Handle<Scene>,
    hammer_scene: Handle<Scene>,
    torch_scene: Handle<Scene>,
}

#[derive(Resource)]
struct ViewAnimations {
    graph: Handle<AnimationGraph>,
    idle: AnimationNodeIndex,
    walk: AnimationNodeIndex,
    run: AnimationNodeIndex,
    jump: AnimationNodeIndex,
    gather: AnimationNodeIndex,
}

#[derive(Component)]
pub(crate) struct ActiveViewAnimation(AnimationNodeIndex);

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
                (setup_view_animations, animate_view_arms, update_viewmodel)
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

/// Tool models: origin = where the right hand grips, handle along +Y,
/// striking head in the Y/Z plane (blade/pick tip towards -Z).
pub(crate) fn spawn_tool_model(
    commands: &mut Commands,
    a: &ViewAssets,
    holder: Entity,
    kind: ItemKind,
) {
    let scene = match kind {
        ItemKind::StoneHatchet => Some((a.axe_scene.clone(), Vec3::new(0.0, -0.22, 0.0), 0.42)),
        ItemKind::WoodenSpear => Some((a.spear_scene.clone(), Vec3::new(0.0, -0.35, 0.0), 0.15)),
        ItemKind::BuildingHammer => {
            Some((a.hammer_scene.clone(), Vec3::new(0.0, -0.12, 0.0), 0.20))
        }
        ItemKind::Torch => Some((a.torch_scene.clone(), Vec3::new(0.0, -0.18, 0.0), 0.45)),
        _ => None,
    };
    if let Some((scene, translation, scale)) = scene {
        let model = commands
            .spawn((
                SceneRoot(scene),
                Transform {
                    translation,
                    scale: Vec3::splat(scale),
                    ..default()
                },
            ))
            .id();
        commands.entity(holder).add_child(model);
        if kind == ItemKind::Torch {
            let light = commands
                .spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.62, 0.25),
                        intensity: 120_000.0,
                        range: 12.0,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.36, -0.04),
                ))
                .id();
            commands.entity(model).add_child(light);
        }
        return;
    }

    let mut parts: Vec<Entity> = Vec::new();
    let q = Quat::IDENTITY;
    let cylinder =
        |commands: &mut Commands, mat: &Handle<StandardMaterial>, y0: f32, y1: f32, d: f32| {
            part(
                commands,
                &a.cyl,
                mat,
                Vec3::new(0.0, (y0 + y1) * 0.5, 0.0),
                q,
                Vec3::new(d, y1 - y0, d),
            )
        };
    match kind {
        ItemKind::StoneHatchet => {
            parts.push(cylinder(commands, &a.wood, -0.28, 0.32, 0.032));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone,
                Vec3::new(0.0, 0.27, -0.06),
                q,
                Vec3::new(0.040, 0.095, 0.130),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone_light,
                Vec3::new(0.0, 0.27, -0.135),
                q,
                Vec3::new(0.012, 0.125, 0.022),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.cloth,
                Vec3::new(0.0, 0.22, 0.0),
                q,
                Vec3::new(0.046, 0.04, 0.046),
            ));
        }
        ItemKind::StonePickaxe => {
            parts.push(cylinder(commands, &a.wood, -0.28, 0.32, 0.032));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone,
                Vec3::new(0.0, 0.30, 0.0),
                q,
                Vec3::new(0.036, 0.046, 0.30),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone_light,
                Vec3::new(0.0, 0.285, -0.17),
                Quat::from_rotation_x(0.45),
                Vec3::new(0.028, 0.034, 0.10),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone_light,
                Vec3::new(0.0, 0.285, 0.17),
                Quat::from_rotation_x(-0.45),
                Vec3::new(0.028, 0.034, 0.10),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.cloth,
                Vec3::new(0.0, 0.25, 0.0),
                q,
                Vec3::new(0.046, 0.04, 0.046),
            ));
        }
        ItemKind::WoodenSpear => {
            parts.push(cylinder(commands, &a.wood, -0.35, 1.0, 0.030));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone,
                Vec3::new(0.0, 1.07, 0.0),
                q,
                Vec3::new(0.045, 0.14, 0.012),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.stone_light,
                Vec3::new(0.0, 1.17, 0.0),
                q,
                Vec3::new(0.022, 0.07, 0.010),
            ));
            parts.push(part(
                commands,
                &a.cube,
                &a.cloth,
                Vec3::new(0.0, 0.99, 0.0),
                q,
                Vec3::new(0.042, 0.035, 0.042),
            ));
        }
        ItemKind::BuildingHammer => {
            parts.push(cylinder(commands, &a.wood, -0.20, 0.25, 0.032));
            parts.push(part(
                commands,
                &a.cube,
                &a.metal,
                Vec3::new(0.0, 0.27, 0.0),
                q,
                Vec3::new(0.060, 0.070, 0.170),
            ));
        }
        ItemKind::Torch => {
            parts.push(cylinder(commands, &a.wood, -0.12, 0.28, 0.040));
            parts.push(part(
                commands,
                &a.cube,
                &a.cloth,
                Vec3::new(0.0, 0.31, 0.0),
                q,
                Vec3::new(0.065, 0.090, 0.065),
            ));
            parts.push(part(
                commands,
                &a.sphere,
                &a.flame,
                Vec3::new(0.0, 0.41, 0.0),
                q,
                Vec3::new(0.075, 0.120, 0.075),
            ));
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
    mut graphs: ResMut<Assets<AnimationGraph>>,
    asset_server: Res<AssetServer>,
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
        wood: mat(0.42, 0.28, 0.14, 0.95),
        stone: mat(0.45, 0.45, 0.47, 1.0),
        stone_light: mat(0.68, 0.68, 0.70, 0.8),
        metal: mat(0.50, 0.50, 0.55, 0.5),
        cloth: mat(0.62, 0.55, 0.40, 1.0),
        axe_scene: asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/tools/Axe.glb")),
        spear_scene: asset_server
            .load(GltfAssetLabel::Scene(0).from_asset("models/tools/Spear.glb")),
        hammer_scene: asset_server
            .load(GltfAssetLabel::Scene(0).from_asset("models/tools/Hammer_Double.glb")),
        torch_scene: asset_server
            .load(GltfAssetLabel::Scene(0).from_asset("models/tools/WoodenTorch.glb")),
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

    let arms_asset = "models/characters/tiao_arms.glb";
    let arms = commands
        .spawn((
            SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(arms_asset))),
            Transform {
                translation: Vec3::new(0.0, -1.15, -0.55),
                rotation: Quat::from_rotation_y(PI),
                scale: Vec3::splat(0.8),
            },
        ))
        .id();
    commands.entity(root).add_child(arms);
    commands.entity(arms).observe(attach_view_item_to_rig);

    let holder = commands
        .spawn((Transform::default(), Visibility::default(), HeldItem))
        .id();
    commands.entity(root).add_child(holder);

    let clips = [
        asset_server.load(GltfAssetLabel::Animation(6).from_asset(arms_asset)),
        asset_server.load(GltfAssetLabel::Animation(1).from_asset(arms_asset)),
        asset_server.load(GltfAssetLabel::Animation(4).from_asset(arms_asset)),
        asset_server.load(GltfAssetLabel::Animation(7).from_asset(arms_asset)),
        asset_server.load(GltfAssetLabel::Animation(5).from_asset(arms_asset)),
    ];
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    commands.insert_resource(ViewAnimations {
        graph: graphs.add(graph),
        idle: nodes[0],
        walk: nodes[1],
        run: nodes[2],
        jump: nodes[3],
        gather: nodes[4],
    });

    commands.insert_resource(assets);
    commands.insert_resource(ViewState::default());
}

fn attach_view_item_to_rig(
    trigger: Trigger<SceneInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&Name>,
    held_items: Query<Entity, With<HeldItem>>,
    animation_players: Query<Entity, With<AnimationPlayer>>,
) {
    let hand_bone = children.iter_descendants(trigger.target()).find(|entity| {
        names
            .get(*entity)
            .is_ok_and(|name| name.as_str() == "Mao_D")
    });
    if let Some(player) = children
        .iter_descendants(trigger.target())
        .find(|entity| animation_players.contains(*entity))
    {
        commands.entity(player).insert(ViewAnimationTarget);
    } else {
        warn!("First-person arm glTF scene has no AnimationPlayer");
    }
    let Ok(holder) = held_items.single() else {
        warn!("Could not find the first-person held-item attachment");
        return;
    };
    let Some(hand_bone) = hand_bone else {
        warn!("First-person arm glTF is missing its expected Mao_D hand bone");
        return;
    };
    commands.entity(holder).insert(Transform::default());
    commands.entity(hand_bone).add_child(holder);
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

fn setup_view_animations(
    mut commands: Commands,
    animations: Option<Res<ViewAnimations>>,
    mut players: Query<
        (Entity, &mut AnimationPlayer),
        (
            With<ViewAnimationTarget>,
            Without<CharacterAnimationTarget>,
            Without<AnimationGraphHandle>,
        ),
    >,
) {
    let Some(animations) = animations else {
        return;
    };
    for (entity, mut player) in &mut players {
        let mut transitions = AnimationTransitions::new();
        transitions
            .play(&mut player, animations.idle, Duration::ZERO)
            .repeat();
        commands.entity(entity).insert((
            AnimationGraphHandle(animations.graph.clone()),
            transitions,
            ActiveViewAnimation(animations.idle),
        ));
    }
}

fn animate_view_arms(
    input: Res<PlayerInput>,
    state: Res<ViewState>,
    animations: Res<ViewAnimations>,
    player: Query<&Player>,
    mut arm_animations: Query<
        (
            &mut AnimationPlayer,
            &mut AnimationTransitions,
            &mut ActiveViewAnimation,
        ),
        (
            With<ViewAnimationTarget>,
            With<ActiveViewAnimation>,
            Without<CharacterAnimationTarget>,
        ),
    >,
) {
    let Ok(player_state) = player.single() else {
        return;
    };
    let moving = input.move_axis.length() > 0.1 && player_state.grounded;
    let sprinting = moving && input.sprint && input.move_axis.y > 0.1 && !input.crouch;
    let target = if !player_state.grounded {
        animations.jump
    } else if state.swing >= 0.0 {
        animations.gather
    } else if moving && sprinting {
        animations.run
    } else if moving {
        animations.walk
    } else {
        animations.idle
    };

    for (mut player, mut transitions, mut active) in &mut arm_animations {
        if active.0 == target {
            continue;
        }
        let animation = transitions.play(&mut player, target, Duration::from_millis(180));
        if target != animations.gather {
            animation.repeat();
        }
        active.0 = target;
    }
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

    root_tf.translation = bob
        + idle
        + sway
        + swing_offset
        + equip
        + sprint_pose
        + Vec3::new(0.0, air - state.landing, 0.0);
    root_tf.rotation = Quat::from_rotation_x(swing_pitch - 0.18 * state.sprint)
        * Quat::from_rotation_z(sway.x * 1.5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swing_returns_to_rest() {
        let (pitch, offset) = swing_offsets(0.999, Some(ItemKind::StoneHatchet));
        assert!(pitch.abs() < 0.05 && offset.length() < 0.05);
    }
}

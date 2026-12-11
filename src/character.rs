//! Full player body for third-person view, and the first/third-person camera
//! toggle (F5 or the CAM touch button).
//!
//! The body uses a rigged, animated glTF character. F5/CAM still blends between
//! the third-person model and the first-person viewmodel.

use std::{
    f32::consts::{FRAC_PI_2, PI},
    time::Duration,
};

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;

use crate::inventory::Inventory;
use crate::items::ItemKind;
use crate::player::{input::PlayerInput, Player, PlayerSet};
use crate::state::{game_not_started, AppState};
use crate::viewmodel::{
    spawn_tool_model, visual_kind, ViewAnimationTarget, ViewAssets, ViewRoot, ViewState,
};
use crate::world::terrain;

const CAMERA_DISTANCE: f32 = 3.0;
const SWITCH_SECONDS: f32 = 0.25;

#[derive(Resource, Default)]
pub struct CameraMode {
    pub third_person: bool,
    /// 0 = first person, 1 = third person (animated).
    pub blend: f32,
}

#[derive(Component)]
struct BodyRoot;

#[derive(Component)]
struct BodyHand;

#[derive(Component)]
pub(crate) struct CharacterAnimationTarget;

#[derive(Resource)]
struct CharacterAnimations {
    graph: Handle<AnimationGraph>,
    idle: AnimationNodeIndex,
    walk: AnimationNodeIndex,
    run: AnimationNodeIndex,
    jump: AnimationNodeIndex,
    gather: AnimationNodeIndex,
}

#[derive(Component)]
pub(crate) struct ActiveCharacterAnimation(AnimationNodeIndex);

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraMode>()
            .add_systems(
                OnEnter(AppState::Playing),
                spawn_character.run_if(game_not_started),
            )
            .add_systems(
                Update,
                (
                    camera_mode,
                    update_character_transform,
                    setup_character_animations,
                    animate_character,
                    update_body_tool,
                )
                    .chain()
                    .after(PlayerSet::Movement)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn spawn_character(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let character_asset = "models/characters/tiao.glb";
    let clips = [
        asset_server.load(GltfAssetLabel::Animation(6).from_asset(character_asset)),
        asset_server.load(GltfAssetLabel::Animation(1).from_asset(character_asset)),
        asset_server.load(GltfAssetLabel::Animation(4).from_asset(character_asset)),
        asset_server.load(GltfAssetLabel::Animation(7).from_asset(character_asset)),
        asset_server.load(GltfAssetLabel::Animation(5).from_asset(character_asset)),
    ];
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    commands.insert_resource(CharacterAnimations {
        graph: graphs.add(graph),
        idle: nodes[0],
        walk: nodes[1],
        run: nodes[2],
        jump: nodes[3],
        gather: nodes[4],
    });

    let root = commands
        .spawn((Transform::default(), Visibility::Hidden, BodyRoot))
        .id();
    let scene = commands
        .spawn((
            SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(character_asset))),
            Transform::from_rotation(Quat::from_rotation_y(PI)),
        ))
        .id();
    commands.entity(root).add_child(scene);
    commands.entity(scene).observe(attach_body_hand_to_rig);

    let hand = commands
        .spawn((
            Transform {
                translation: Vec3::new(0.28, 1.05, 0.0),
                rotation: Quat::from_rotation_x(-FRAC_PI_2),
                ..default()
            },
            Visibility::default(),
            BodyHand,
        ))
        .id();
    commands.entity(root).add_child(hand);
}

#[allow(clippy::type_complexity)]
fn camera_mode(
    time: Res<Time>,
    input: Res<PlayerInput>,
    mut mode: ResMut<CameraMode>,
    mut was_pressed: Local<bool>,
    mut camera: Query<&mut Transform, With<Camera3d>>,
    mut body: Query<&mut Visibility, (With<BodyRoot>, Without<ViewRoot>)>,
    mut arms: Query<&mut Visibility, (With<ViewRoot>, Without<BodyRoot>)>,
) {
    if input.camera && !*was_pressed {
        let next = !mode.third_person;
        mode.third_person = next;
    }
    *was_pressed = input.camera;

    let target = if mode.third_person { 1.0 } else { 0.0 };
    let step = time.delta_secs().min(0.05) / SWITCH_SECONDS;
    let blend = if mode.blend < target {
        (mode.blend + step).min(target)
    } else {
        (mode.blend - step).max(target)
    };
    if (blend - mode.blend).abs() > 1e-5 {
        mode.blend = blend;
    }

    // No overlap: first-person arms and the full body are never shown together.
    let show_body = blend > 0.15;
    let (body_vis, arm_vis) = if show_body {
        (Visibility::Inherited, Visibility::Hidden)
    } else {
        (Visibility::Hidden, Visibility::Inherited)
    };
    for mut v in &mut body {
        if *v != body_vis {
            *v = body_vis;
        }
    }
    for mut v in &mut arms {
        if *v != arm_vis {
            *v = arm_vis;
        }
    }

    // Pull the camera back over the right shoulder, never below the ground.
    if blend > 0.001 {
        if let Ok(mut tf) = camera.single_mut() {
            let s = smooth(blend);
            let back = tf.rotation * Vec3::Z;
            let right = tf.rotation * Vec3::X;
            tf.translation += back * CAMERA_DISTANCE * s + right * 0.4 * s + Vec3::Y * 0.3 * s;
            let floor = terrain::ground_height(tf.translation.x, tf.translation.z) + 0.4;
            if tf.translation.y < floor {
                tf.translation.y = floor;
            }
        }
    }
}

fn update_character_transform(
    input: Res<PlayerInput>,
    player: Query<&Player>,
    mut root: Query<&mut Transform, With<BodyRoot>>,
) {
    let (Ok(player), Ok(mut transform)) = (player.single(), root.single_mut()) else {
        return;
    };
    transform.translation = player.feet;
    transform.rotation = Quat::from_rotation_y(player.yaw);
    transform.scale.y = if input.crouch { 0.82 } else { 1.0 };
}

fn attach_body_hand_to_rig(
    trigger: Trigger<SceneInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&Name>,
    hands: Query<Entity, With<BodyHand>>,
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
        commands.entity(player).insert(CharacterAnimationTarget);
    } else {
        warn!("Character glTF scene has no AnimationPlayer");
    }
    let Ok(hand) = hands.single() else {
        warn!("Could not find the survivor's held-item attachment");
        return;
    };
    let Some(hand_bone) = hand_bone else {
        warn!("Character glTF is missing its expected Mao_D hand bone");
        return;
    };
    commands
        .entity(hand)
        .insert(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    commands.entity(hand_bone).add_child(hand);
}

fn setup_character_animations(
    mut commands: Commands,
    animations: Option<Res<CharacterAnimations>>,
    mut players: Query<
        (Entity, &mut AnimationPlayer),
        (
            With<CharacterAnimationTarget>,
            Without<ViewAnimationTarget>,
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
            ActiveCharacterAnimation(animations.idle),
        ));
    }
}

fn animate_character(
    input: Res<PlayerInput>,
    view_state: Res<ViewState>,
    animations: Res<CharacterAnimations>,
    player: Query<&Player>,
    mut characters: Query<
        (
            &mut AnimationPlayer,
            &mut AnimationTransitions,
            &mut ActiveCharacterAnimation,
        ),
        (
            With<CharacterAnimationTarget>,
            With<ActiveCharacterAnimation>,
            Without<ViewAnimationTarget>,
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
    } else if view_state.swing >= 0.0 {
        animations.gather
    } else if moving && sprinting {
        animations.run
    } else if moving {
        animations.walk
    } else {
        animations.idle
    };

    for (mut player, mut transitions, mut active) in &mut characters {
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

/// Keeps the tool in the third-person hand in sync with the hotbar.
fn update_body_tool(
    mut commands: Commands,
    inventory: Res<Inventory>,
    assets: Option<Res<ViewAssets>>,
    mut shown_tool: Local<Option<ItemKind>>,
    hand: Query<Entity, With<BodyHand>>,
) {
    let (Some(assets), Ok(hand)) = (assets, hand.single()) else {
        return;
    };
    let wanted = visual_kind(inventory.selected_kind());
    if wanted == *shown_tool {
        return;
    }
    commands.entity(hand).despawn_related::<Children>();
    if let Some(kind) = wanted {
        spawn_tool_model(&mut commands, &assets, hand, kind);
    }
    *shown_tool = wanted;
}

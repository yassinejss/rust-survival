//! Full player body for third-person view, and the first/third-person camera
//! toggle (F5 or the CAM touch button).
//!
//! The body is an original low-poly figure built from boxes: head with face
//! (eyes, nose, mouth, hair/beanie), neck, hoodie torso, sleeves, hands, trousers
//! and boots. Legs and arms swing while walking/running; the right hand holds
//! the selected tool. In first person the body is hidden and the first-person
//! arms (see `viewmodel`) are shown instead; in third person the reverse.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::inventory::Inventory;
use crate::items::ItemKind;
use crate::player::{input::PlayerInput, Player, PlayerSet};
use crate::state::{game_not_started, AppState};
use crate::viewmodel::{spawn_tool_model, swing_offsets, visual_kind, ViewAssets, ViewRoot, ViewState};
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

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Limb {
    LeftLeg,
    RightLeg,
    LeftArm,
    RightArm,
}

#[derive(Component)]
struct BodyHand;

#[derive(Default)]
struct BodyAnim {
    phase: f32,
    amp: f32,
    crouch: f32,
    shown_tool: Option<ItemKind>,
}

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
                (camera_mode, animate_body, update_body_tool)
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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let mut mat = |r: f32, g: f32, b: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.95,
            reflectance: 0.1,
            ..default()
        })
    };
    let skin = mat(0.87, 0.68, 0.54);
    let skin_dark = mat(0.76, 0.57, 0.44);
    let hoodie = mat(0.27, 0.32, 0.22);
    let pants = mat(0.22, 0.25, 0.30);
    let boots = mat(0.20, 0.14, 0.10);
    let beanie = mat(0.55, 0.20, 0.12);
    let dark = mat(0.06, 0.05, 0.05);
    let lips = mat(0.55, 0.28, 0.26);

    let part = |commands: &mut Commands, m: &Handle<StandardMaterial>, pos: Vec3, size: Vec3| {
        commands
            .spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(m.clone()),
                Transform {
                    translation: pos,
                    scale: size,
                    ..default()
                },
            ))
            .id()
    };

    let root = commands
        .spawn((
            Transform::default(),
            Visibility::Hidden,
            BodyRoot,
        ))
        .id();

    // Static parts: torso, neck, head, face, beanie.
    let statics = [
        part(&mut commands, &hoodie, Vec3::new(0.0, 1.07, 0.0), Vec3::new(0.44, 0.56, 0.24)),
        part(&mut commands, &skin, Vec3::new(0.0, 1.39, 0.0), Vec3::new(0.10, 0.10, 0.10)),
        part(&mut commands, &skin, Vec3::new(0.0, 1.57, 0.0), Vec3::new(0.24, 0.26, 0.24)),
        part(&mut commands, &beanie, Vec3::new(0.0, 1.72, 0.0), Vec3::new(0.27, 0.10, 0.27)),
        part(&mut commands, &dark, Vec3::new(-0.055, 1.59, -0.122), Vec3::new(0.035, 0.030, 0.010)),
        part(&mut commands, &dark, Vec3::new(0.055, 1.59, -0.122), Vec3::new(0.035, 0.030, 0.010)),
        part(&mut commands, &skin_dark, Vec3::new(0.0, 1.55, -0.132), Vec3::new(0.034, 0.045, 0.030)),
        part(&mut commands, &lips, Vec3::new(0.0, 1.49, -0.122), Vec3::new(0.065, 0.013, 0.010)),
        part(&mut commands, &hoodie, Vec3::new(0.0, 1.37, 0.07), Vec3::new(0.30, 0.10, 0.12)),
    ];
    for e in statics {
        commands.entity(root).add_child(e);
    }

    // Legs: pivot at the hip, mesh hangs below.
    for (limb, x) in [(Limb::LeftLeg, -0.115), (Limb::RightLeg, 0.115)] {
        let pivot = commands
            .spawn((Transform::from_xyz(x, 0.80, 0.0), Visibility::default(), limb))
            .id();
        let leg = part(&mut commands, &pants, Vec3::new(0.0, -0.38, 0.0), Vec3::new(0.18, 0.76, 0.20));
        let boot = part(&mut commands, &boots, Vec3::new(0.0, -0.74, -0.03), Vec3::new(0.19, 0.12, 0.28));
        commands.entity(pivot).add_child(leg);
        commands.entity(pivot).add_child(boot);
        commands.entity(root).add_child(pivot);
    }

    // Arms: pivot at the shoulder; the right hand node carries the tool.
    for (limb, x) in [(Limb::LeftArm, -0.285), (Limb::RightArm, 0.285)] {
        let pivot = commands
            .spawn((Transform::from_xyz(x, 1.30, 0.0), Visibility::default(), limb))
            .id();
        let sleeve = part(&mut commands, &hoodie, Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.13, 0.44, 0.14));
        let hand = part(&mut commands, &skin, Vec3::new(0.0, -0.50, 0.0), Vec3::new(0.10, 0.11, 0.10));
        commands.entity(pivot).add_child(sleeve);
        commands.entity(pivot).add_child(hand);
        if limb == Limb::RightArm {
            // Tool handle runs across the fist (arm-frame -Z).
            let holder = commands
                .spawn((
                    Transform {
                        translation: Vec3::new(0.0, -0.52, 0.0),
                        rotation: Quat::from_rotation_x(-FRAC_PI_2),
                        scale: Vec3::ONE,
                    },
                    Visibility::default(),
                    BodyHand,
                ))
                .id();
            commands.entity(pivot).add_child(holder);
        }
        commands.entity(root).add_child(pivot);
    }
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate_body(
    time: Res<Time>,
    input: Res<PlayerInput>,
    state: Res<ViewState>,
    inventory: Res<Inventory>,
    mode: Res<CameraMode>,
    mut anim: Local<BodyAnim>,
    player: Query<&Player>,
    mut root: Query<&mut Transform, (With<BodyRoot>, Without<Limb>)>,
    mut limbs: Query<(&mut Transform, &Limb), Without<BodyRoot>>,
) {
    if mode.blend < 0.05 {
        return;
    }
    let (Ok(p), Ok(mut root_tf)) = (player.single(), root.single_mut()) else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let k = 1.0 - (-8.0 * dt).exp();

    let moving = input.move_axis.length() > 0.1 && p.grounded;
    let sprinting = moving && input.sprint && input.move_axis.y > 0.1 && !input.crouch;
    let speed = if !moving {
        0.0
    } else if sprinting {
        9.0
    } else if input.crouch {
        3.0
    } else {
        6.0
    };
    let amp_target = if sprinting {
        0.95
    } else if moving {
        0.65
    } else {
        0.0
    };
    anim.amp += (amp_target - anim.amp) * k;
    anim.phase += dt * speed;
    let crouch_target = if input.crouch { 1.0 } else { 0.0 };
    anim.crouch += (crouch_target - anim.crouch) * k;

    root_tf.translation = p.feet;
    root_tf.rotation = Quat::from_rotation_y(p.yaw);
    root_tf.scale = Vec3::new(1.0, 1.0 - 0.18 * anim.crouch, 1.0);

    let swing = (anim.phase).sin() * anim.amp;
    let airborne = !p.grounded;
    let holding = visual_kind(inventory.selected_kind()).is_some();
    let idle = (time.elapsed_secs() * 1.7).sin() * 0.03;

    for (mut tf, limb) in &mut limbs {
        let target = match limb {
            Limb::LeftLeg => {
                if airborne { 0.5 } else { swing }
            }
            Limb::RightLeg => {
                if airborne { -0.3 } else { -swing }
            }
            Limb::LeftArm => {
                if airborne { -0.6 } else { -swing * 0.8 + idle }
            }
            Limb::RightArm => {
                if holding {
                    let mut angle = 0.9 - swing * 0.15;
                    if state.swing >= 0.0 {
                        let (pitch, _) = swing_offsets(state.swing, inventory.selected_kind());
                        angle += pitch * 1.5;
                    }
                    angle
                } else if airborne {
                    -0.6
                } else {
                    swing * 0.8 - idle
                }
            }
        };
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_x(target), 1.0 - (-18.0 * dt).exp());
    }
}

/// Keeps the tool in the third-person hand in sync with the hotbar.
fn update_body_tool(
    mut commands: Commands,
    inventory: Res<Inventory>,
    assets: Option<Res<ViewAssets>>,
    mut anim: Local<BodyAnim>,
    hand: Query<Entity, With<BodyHand>>,
) {
    let (Some(assets), Ok(hand)) = (assets, hand.single()) else {
        return;
    };
    let wanted = visual_kind(inventory.selected_kind());
    if wanted == anim.shown_tool {
        return;
    }
    commands.entity(hand).despawn_related::<Children>();
    if let Some(kind) = wanted {
        spawn_tool_model(&mut commands, &assets, hand, kind);
    }
    anim.shown_tool = wanted;
}

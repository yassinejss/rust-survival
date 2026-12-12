//! First-person controller. Collision is against the procedural height field
//! (`terrain::ground_height`), so it always matches what is rendered.

pub mod input;

use bevy::prelude::*;

use crate::building::{self, Structures};
use crate::game::sky_color;
use crate::settings::GameSettings;
use crate::state::AppState;
use crate::survival::Vitals;
use crate::world::terrain::{self, SEA_LEVEL};
use crate::world::{fog_range, ChunkViewer};
use input::PlayerInput;

/// Horizontal radius of the player's collision circle (metres).
const PLAYER_RADIUS: f32 = 0.35;
const EYE_STAND: f32 = 1.7;
const EYE_CROUCH: f32 = 1.1;
const WALK_SPEED: f32 = 4.2;
const SPRINT_SPEED: f32 = 7.0;
const CROUCH_SPEED: f32 = 2.0;
const JUMP_SPEED: f32 = 7.0;
const GRAVITY: f32 = 20.0;
/// Steepest slope (rise / run) the player can walk up.
const MAX_WALK_SLOPE: f32 = 1.2;
/// Water deeper than this (metres) makes the player swim instead of walk.
const SWIM_DEPTH: f32 = 1.3;
/// Radians of rotation per logical pixel of finger/mouse movement at sensitivity 1.0.
const BASE_LOOK_SPEED: f32 = 0.0035;

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub enum PlayerSet {
    /// Systems that write `PlayerInput` run here.
    Input,
    Movement,
}

#[derive(Component)]
pub struct Player {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub velocity: Vec3,
    pub grounded: bool,
    pub eye_height: f32,
    bob_phase: f32,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerInput>()
            .configure_sets(Update, (PlayerSet::Input, PlayerSet::Movement).chain())
            .add_systems(Startup, spawn_player)
            .add_systems(PreUpdate, input::clear_input)
            .add_systems(
                Update,
                player_movement
                    .in_set(PlayerSet::Movement)
                    .run_if(in_state(AppState::Playing)),
            );
        #[cfg(not(target_os = "android"))]
        app.add_systems(
            Update,
            input::desktop_input
                .in_set(PlayerSet::Input)
                .run_if(in_state(AppState::Playing)),
        );
    }
}

fn spawn_player(mut commands: Commands, settings: Res<GameSettings>) {
    let (x, z) = terrain::find_spawn();
    let feet = Vec3::new(x, terrain::ground_height(x, z), z);
    let (fog_start, fog_end) = fog_range(settings.view_distance_chunks);

    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 75.0_f32.to_radians(),
            near: 0.1,
            far: 2000.0,
            ..default()
        }),
        // No MSAA: too expensive on mobile GPUs.
        Msaa::Off,
        Visibility::default(),
        Transform::from_translation(feet + Vec3::Y * EYE_STAND),
        DistanceFog {
            color: sky_color(),
            falloff: FogFalloff::Linear {
                start: fog_start,
                end: fog_end,
            },
            ..default()
        },
        Player {
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: Vec3::ZERO,
            grounded: false,
            eye_height: EYE_STAND,
            bob_phase: 0.0,
        },
        ChunkViewer,
    ));
}

fn walkable(from: Vec3, to: Vec3) -> bool {
    let run = ((to.x - from.x).powi(2) + (to.z - from.z).powi(2)).sqrt();
    if run < 1e-6 {
        return true;
    }
    let rise = terrain::ground_height(to.x, to.z) - terrain::ground_height(from.x, from.z);
    rise / run <= MAX_WALK_SLOPE
}

fn player_movement(
    time: Res<Time>,
    input: Res<PlayerInput>,
    settings: Res<GameSettings>,
    vitals: Res<Vitals>,
    structures: Res<Structures>,
    mut query: Query<(&mut Transform, &mut Player)>,
) {
    let Ok((mut transform, mut p)) = query.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }

    // Look.
    let look_speed = BASE_LOOK_SPEED * settings.look_sensitivity;
    p.yaw -= input.look_delta.x * look_speed;
    p.pitch = (p.pitch - input.look_delta.y * look_speed).clamp(-1.5, 1.5);

    // Wish velocity on the horizontal plane.
    let forward = Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos());
    let right = Vec3::new(p.yaw.cos(), 0.0, -p.yaw.sin());
    let axis = input.move_axis.clamp_length_max(1.0);
    let crouching = input.crouch;
    let sprinting = input.sprint && axis.y > 0.1 && !crouching && vitals.stamina > 1.0;

    let here_ground = terrain::ground_height(p.feet.x, p.feet.z);
    let swimming_now = here_ground < SEA_LEVEL - SWIM_DEPTH;

    let mut speed = if crouching {
        CROUCH_SPEED
    } else if sprinting {
        SPRINT_SPEED
    } else {
        WALK_SPEED
    };
    if swimming_now {
        speed *= 0.6;
    }
    let wish = (right * axis.x + forward * axis.y) * speed;
    let accel = if p.grounded || swimming_now {
        14.0
    } else {
        3.0
    };
    let t = (accel * dt).min(1.0);
    p.velocity.x += (wish.x - p.velocity.x) * t;
    p.velocity.z += (wish.z - p.velocity.z) * t;

    // Horizontal move, refusing slopes that are too steep (with axis-wise sliding).
    let step = Vec3::new(p.velocity.x * dt, 0.0, p.velocity.z * dt);
    let step_x = Vec3::new(step.x, 0.0, 0.0);
    let step_z = Vec3::new(0.0, 0.0, step.z);
    let mut feet = p.feet;
    if !p.grounded || walkable(feet, feet + step) {
        feet += step;
    } else if walkable(feet, feet + step_x) {
        feet += step_x;
    } else if walkable(feet, feet + step_z) {
        feet += step_z;
    } else {
        p.velocity.x = 0.0;
        p.velocity.z = 0.0;
    }

    // Trees and rocks are solid.
    feet = crate::world::chunk::push_out_of_props(feet, PLAYER_RADIUS);
    feet = building::push_out_of_structures(&structures, feet, PLAYER_RADIUS);

    // Vertical: swim, or gravity + ground contact.
    let mut ground = terrain::ground_height(feet.x, feet.z);
    if let Some(floor) = building::floor_height(&structures, feet.x, feet.z, feet.y) {
        ground = ground.max(floor);
    }
    if ground < SEA_LEVEL - SWIM_DEPTH {
        let target = SEA_LEVEL - 1.0;
        feet.y += (target - feet.y) * (6.0 * dt).min(1.0);
        p.velocity.y = 0.0;
        p.grounded = false;
    } else {
        let was_grounded = p.grounded;
        if was_grounded && input.jump && !crouching {
            p.velocity.y = JUMP_SPEED;
        }
        p.velocity.y -= GRAVITY * dt;
        feet.y += p.velocity.y * dt;
        // Land, or stick to the ground when walking downhill.
        if feet.y <= ground || (was_grounded && p.velocity.y <= 0.0 && feet.y - ground < 0.4) {
            feet.y = ground;
            p.velocity.y = 0.0;
            p.grounded = true;
        } else {
            p.grounded = false;
        }
    }
    p.feet = feet;

    // Camera: smooth crouch + a little head bob while walking.
    let target_eye = if crouching { EYE_CROUCH } else { EYE_STAND };
    p.eye_height += (target_eye - p.eye_height) * (10.0 * dt).min(1.0);
    let horizontal_speed = Vec2::new(p.velocity.x, p.velocity.z).length();
    let mut bob = 0.0;
    if p.grounded && horizontal_speed > 0.5 {
        p.bob_phase += horizontal_speed * dt * 2.2;
        bob = p.bob_phase.sin() * (horizontal_speed / SPRINT_SPEED).min(1.0) * 0.045;
    }
    transform.translation = feet + Vec3::Y * (p.eye_height + bob);
    transform.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
}

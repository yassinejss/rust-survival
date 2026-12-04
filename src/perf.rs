//! Performance helpers: FPS cap, adaptive quality, shadow toggle.

use std::time::{Duration, Instant};

use bevy::prelude::*;

use crate::settings::GameSettings;
use crate::state::AppState;
use crate::survival::Toast;

/// Seconds of low FPS before the render distance is lowered one step.
const LOW_FPS_SECONDS: f32 = 6.0;
/// Quiet time after a change (and after starting) so streaming can settle.
const SETTLE_SECONDS: f32 = 10.0;

pub struct PerfPlugin;

impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (apply_shadows, adaptive_quality))
            .add_systems(Last, frame_limiter);
    }
}

/// Sleeps at the end of the frame so the game never exceeds `fps_limit`.
fn frame_limiter(settings: Res<GameSettings>, mut last: Local<Option<Instant>>) {
    let target = Duration::from_secs_f64(1.0 / settings.fps_limit.max(1) as f64);
    if let Some(previous) = *last {
        let elapsed = previous.elapsed();
        if elapsed < target {
            std::thread::sleep(target - elapsed);
        }
    }
    *last = Some(Instant::now());
}

fn apply_shadows(settings: Res<GameSettings>, mut suns: Query<&mut DirectionalLight>) {
    if !settings.is_changed() {
        return;
    }
    for mut sun in &mut suns {
        if sun.shadows_enabled != settings.shadows {
            sun.shadows_enabled = settings.shadows;
        }
    }
}

/// While playing: if the smoothed FPS stays well below the cap for a while,
/// lower the render distance one step (never raises it again by itself).
fn adaptive_quality(
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut settings: ResMut<GameSettings>,
    mut toast: ResMut<Toast>,
    mut smoothed: Local<f32>,
    mut low_for: Local<f32>,
    mut settle: Local<f32>,
) {
    if *state.get() != AppState::Playing {
        *settle = SETTLE_SECONDS;
        *low_for = 0.0;
        return;
    }
    let dt = time.delta_secs().max(1e-4);
    let fps = 1.0 / dt;
    *smoothed = if *smoothed == 0.0 {
        fps
    } else {
        *smoothed * 0.97 + fps * 0.03
    };
    if *settle > 0.0 {
        *settle -= dt;
        return;
    }
    if !settings.adaptive_quality {
        return;
    }
    let threshold = settings.fps_limit as f32 * 0.8;
    if *smoothed < threshold {
        *low_for += dt;
    } else {
        *low_for = 0.0;
    }
    if *low_for > LOW_FPS_SECONDS {
        *low_for = 0.0;
        *settle = SETTLE_SECONDS;
        if settings.lower_view_distance() {
            toast.show(format!(
                "Low FPS: render distance lowered to {}",
                settings.view_distance_chunks
            ));
        }
    }
}

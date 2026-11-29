use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};

use crate::player::PlayerPlugin;
use crate::settings::SettingsPlugin;
use crate::ui::UiPlugin;
use crate::world::WorldPlugin;

/// Colour of the sky / distance fog.
pub fn sky_color() -> Color {
    Color::srgb(0.60, 0.74, 0.90)
}

fn primary_window() -> Window {
    if cfg!(target_os = "android") {
        Window {
            mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            resizable: false,
            ..default()
        }
    } else {
        Window {
            title: "Rust Survival".into(),
            resolution: (1280.0, 720.0).into(),
            ..default()
        }
    }
}

/// Builds and runs the whole game. Called from `main.rs` (desktop) and from
/// the `#[bevy_main]` entry point (Android).
pub fn run() {
    App::new()
        .insert_resource(ClearColor(sky_color()))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.75, 0.82, 1.0),
            brightness: 450.0,
            ..default()
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(primary_window()),
            ..default()
        }))
        .add_plugins((SettingsPlugin, WorldPlugin, PlayerPlugin, UiPlugin))
        .run();
}

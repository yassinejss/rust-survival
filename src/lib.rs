//! Rust Survival: an original open-world survival game built with Bevy.
//!
//! Module overview:
//! - `game`     app assembly (plugins, window, global resources)
//! - `settings` graphics presets and player settings
//! - `world`    procedural terrain, chunk meshing and streaming
//! - `player`   first-person controller and input abstraction
//! - `ui`       HUD and touchscreen controls

pub mod building;
pub mod character;
pub mod game;
pub mod interact;
pub mod inventory;
pub mod items;
pub mod menu;
pub mod perf;
pub mod player;
pub mod save;
pub mod settings;
pub mod settings_menu;
pub mod state;
pub mod survival;
pub mod ui;
pub mod viewmodel;
pub mod world;

pub use game::run;

#[cfg(target_os = "android")]
use bevy::prelude::bevy_main;

/// Android entry point: `#[bevy_main]` generates the `android_main` symbol
/// that GameActivity calls.
#[cfg(target_os = "android")]
#[bevy_main]
fn main() {
    run();
}

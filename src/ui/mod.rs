//! HUD, hotbar/inventory/crafting panel and touchscreen controls.

pub mod hud;
pub mod maps;
pub mod panels;
pub mod touch;

use bevy::prelude::*;

use crate::player::PlayerSet;
use crate::state::{game_not_started, AppState};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<touch::JoystickState>()
            .init_resource::<panels::PanelState>()
            .init_resource::<maps::MapState>()
            .add_systems(
                OnEnter(AppState::Playing),
                (
                    hud::setup_hud,
                    touch::setup_touch_ui,
                    panels::setup_panels,
                    maps::setup_map,
                )
                    .run_if(game_not_started),
            )
            .add_systems(
                Update,
                (
                    hud::update_debug_text,
                    hud::update_vitals_hud,
                    hud::update_toast_text,
                    touch::layout_touch_ui,
                    panels::ui_actions,
                    panels::refresh_ui,
                    maps::update_map.after(PlayerSet::Movement),
                )
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                Update,
                touch::touch_input
                    .in_set(PlayerSet::Input)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

//! HUD and touchscreen controls.

pub mod hud;
pub mod touch;

use bevy::prelude::*;

use crate::player::PlayerSet;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<touch::JoystickState>()
            .add_systems(Startup, (hud::setup_hud, touch::setup_touch_ui))
            .add_systems(Update, (hud::update_debug_text, touch::layout_touch_ui))
            .add_systems(Update, touch::touch_input.in_set(PlayerSet::Input));
    }
}

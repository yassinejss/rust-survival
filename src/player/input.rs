//! Input abstraction: touch (Android) and keyboard/mouse (desktop testing)
//! both write into `PlayerInput`; the movement system only reads it.

use bevy::prelude::*;

#[cfg(not(target_os = "android"))]
use bevy::input::mouse::AccumulatedMouseMotion;
#[cfg(not(target_os = "android"))]
use bevy::window::{CursorGrabMode, PrimaryWindow};

#[derive(Resource, Default, Debug)]
pub struct PlayerInput {
    /// x = strafe right, y = forward. Length <= 1.
    pub move_axis: Vec2,
    /// Look movement this frame in logical pixels (x right, y down).
    pub look_delta: Vec2,
    pub jump: bool,
    pub sprint: bool,
    pub crouch: bool,
    /// Gather from the tree/rock in front of the player.
    pub interact: bool,
    /// Eat one food item.
    pub eat: bool,
    /// Place the previewed building piece.
    pub place: bool,
    /// Toggle first/third-person camera (F5 or the CAM button).
    pub camera: bool,
    /// Toggle the regional world map.
    pub map: bool,
}

pub fn clear_input(mut input: ResMut<PlayerInput>) {
    *input = PlayerInput::default();
}

/// WASD + mouse look + Space/Shift/Ctrl. Click to capture the mouse, Esc to release.
#[cfg(not(target_os = "android"))]
pub fn desktop_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut input: ResMut<PlayerInput>,
    panel: Res<crate::ui::panels::PanelState>,
    map: Res<crate::ui::maps::MapState>,
) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    if panel.open {
        return;
    }
    input.map |= keys.just_pressed(KeyCode::KeyM);
    if map.open {
        return;
    }
    if mouse.just_pressed(MouseButton::Left) {
        window.cursor_options.grab_mode = CursorGrabMode::Confined;
        window.cursor_options.visible = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        window.cursor_options.grab_mode = CursorGrabMode::None;
        window.cursor_options.visible = true;
    }
    if window.cursor_options.grab_mode != CursorGrabMode::None {
        input.look_delta += motion.delta;
    }

    let mut axis = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        axis.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        axis.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        axis.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        axis.x -= 1.0;
    }
    if axis != Vec2::ZERO {
        input.move_axis = axis.normalize();
    }
    input.jump |= keys.pressed(KeyCode::Space);
    input.sprint |= keys.pressed(KeyCode::ShiftLeft);
    input.crouch |= keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyC);
    input.interact |= keys.pressed(KeyCode::KeyE);
    input.eat |= keys.pressed(KeyCode::KeyF);
    input.place |= keys.pressed(KeyCode::KeyR);
    input.camera |= keys.just_pressed(KeyCode::F5);
}

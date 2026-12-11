//! Touchscreen controls.
//!
//! Layout (landscape):
//! - left half of the screen: floating virtual joystick (appears where you touch)
//! - right half: swipe to look around
//! - bottom right: JUMP, RUN (hold) and CROUCH (hold) buttons
//!
//! Zones are decided by where a touch *started*, so dragging a finger off a
//! button or out of the joystick area does not change its role. Hit testing is
//! done by hand because Bevy's UI `Interaction` does not handle multi-touch.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::player::input::PlayerInput;
use crate::ui::maps::MapState;
use crate::ui::panels::PanelState;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchButton {
    Jump,
    Crouch,
    Sprint,
    Interact,
    Eat,
    Place,
    Camera,
    Map,
}

impl TouchButton {
    const ALL: [TouchButton; 8] = [
        TouchButton::Jump,
        TouchButton::Crouch,
        TouchButton::Sprint,
        TouchButton::Interact,
        TouchButton::Eat,
        TouchButton::Place,
        TouchButton::Camera,
        TouchButton::Map,
    ];

    fn label(self) -> &'static str {
        match self {
            TouchButton::Jump => "JUMP",
            TouchButton::Crouch => "CROUCH",
            TouchButton::Sprint => "RUN",
            TouchButton::Interact => "USE",
            TouchButton::Eat => "EAT",
            TouchButton::Place => "PLACE",
            TouchButton::Camera => "CAM",
            TouchButton::Map => "MAP",
        }
    }
}

#[derive(Component)]
pub struct JoystickBase;

#[derive(Component)]
pub struct JoystickKnob;

#[derive(Resource, Default)]
pub struct JoystickState {
    pub active: bool,
    pub center: Vec2,
    pub knob: Vec2,
}

/// Screen rectangle (logical pixels, origin top-left) of a button.
pub fn button_rect(kind: TouchButton, width: f32, height: f32) -> Rect {
    let size = height * 0.17;
    let margin = height * 0.05;
    let min = match kind {
        TouchButton::Jump => Vec2::new(width - margin - size, height - margin - size),
        TouchButton::Sprint => Vec2::new(width - margin - 2.3 * size, height - margin - size),
        TouchButton::Crouch => Vec2::new(width - margin - size, height - margin - 2.3 * size),
        TouchButton::Interact => Vec2::new(width - margin - size, height - margin - 3.6 * size),
        TouchButton::Eat => Vec2::new(width - margin - 2.3 * size, height - margin - 2.3 * size),
        TouchButton::Place => Vec2::new(width - margin - 3.6 * size, height - margin - size),
        TouchButton::Camera => Vec2::new(width - margin - 2.3 * size, height - margin - 3.6 * size),
        TouchButton::Map => Vec2::new(margin, height * 0.25),
    };
    Rect::from_corners(min, min + Vec2::splat(size))
}

fn button_at(point: Vec2, width: f32, height: f32) -> Option<TouchButton> {
    TouchButton::ALL
        .into_iter()
        .find(|kind| button_rect(*kind, width, height).contains(point))
}

pub fn touch_input(
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut input: ResMut<PlayerInput>,
    mut joystick: ResMut<JoystickState>,
    mut last_look_position: Local<HashMap<u64, Vec2>>,
    panel: Res<PanelState>,
    map: Res<MapState>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    if panel.open {
        joystick.active = false;
        return;
    }
    let (width, height) = (window.width(), window.height());
    if map.open {
        joystick.active = false;
        if touches
            .iter()
            .any(|touch| button_at(touch.start_position(), width, height) == Some(TouchButton::Map))
        {
            input.map = true;
        }
        return;
    }
    let joystick_radius = height * 0.14;

    joystick.active = false;
    let mut joystick_taken = false;

    for touch in touches.iter() {
        let start = touch.start_position();
        let position = touch.position();

        if let Some(button) = button_at(start, width, height) {
            match button {
                TouchButton::Jump => input.jump = true,
                TouchButton::Crouch => input.crouch = true,
                TouchButton::Sprint => input.sprint = true,
                TouchButton::Interact => input.interact = true,
                TouchButton::Eat => input.eat = true,
                TouchButton::Place => input.place = true,
                TouchButton::Camera => input.camera = true,
                TouchButton::Map => input.map = true,
            }
        } else if start.x < width * 0.5 {
            if !joystick_taken {
                joystick_taken = true;
                let offset = ((position - start) / joystick_radius).clamp_length_max(1.0);
                // Screen y grows downwards, "forward" is up.
                input.move_axis = Vec2::new(offset.x, -offset.y);
                joystick.active = true;
                joystick.center = start;
                joystick.knob = start + offset * joystick_radius;
            }
        } else {
            let previous = last_look_position
                .get(&touch.id())
                .copied()
                .unwrap_or(position);
            input.look_delta += position - previous;
            last_look_position.insert(touch.id(), position);
        }
    }

    last_look_position.retain(|id, _| touches.get_pressed(*id).is_some());
}

pub fn setup_touch_ui(mut commands: Commands) {
    // The overlay is only needed on phones; desktop uses keyboard + mouse.
    if !cfg!(target_os = "android") {
        return;
    }

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)),
        Visibility::Hidden,
        JoystickBase,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.35)),
        Visibility::Hidden,
        JoystickKnob,
    ));

    for kind in TouchButton::ALL {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                kind,
            ))
            .with_children(|parent| {
                parent.spawn((
                    Text::new(kind.label()),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));
            });
    }
}

#[allow(clippy::type_complexity)]
pub fn layout_touch_ui(
    windows: Query<&Window, With<PrimaryWindow>>,
    input: Res<PlayerInput>,
    joystick: Res<JoystickState>,
    mut buttons: Query<(&TouchButton, &mut Node, &mut BackgroundColor)>,
    mut base: Query<(&mut Node, &mut Visibility), (With<JoystickBase>, Without<TouchButton>)>,
    mut knob: Query<
        (&mut Node, &mut Visibility),
        (
            With<JoystickKnob>,
            Without<TouchButton>,
            Without<JoystickBase>,
        ),
    >,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let (width, height) = (window.width(), window.height());

    for (kind, mut node, mut color) in &mut buttons {
        let rect = button_rect(*kind, width, height);
        node.left = Val::Px(rect.min.x);
        node.top = Val::Px(rect.min.y);
        node.width = Val::Px(rect.width());
        node.height = Val::Px(rect.height());
        let pressed = match kind {
            TouchButton::Jump => input.jump,
            TouchButton::Crouch => input.crouch,
            TouchButton::Sprint => input.sprint,
            TouchButton::Interact => input.interact,
            TouchButton::Eat => input.eat,
            TouchButton::Place => input.place,
            TouchButton::Camera => input.camera,
            TouchButton::Map => input.map,
        };
        color.0 = Color::srgba(1.0, 1.0, 1.0, if pressed { 0.38 } else { 0.16 });
    }

    let visibility = if joystick.active {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let base_radius = height * 0.14;
    let knob_radius = base_radius * 0.4;
    for (mut node, mut vis) in &mut base {
        node.left = Val::Px(joystick.center.x - base_radius);
        node.top = Val::Px(joystick.center.y - base_radius);
        node.width = Val::Px(base_radius * 2.0);
        node.height = Val::Px(base_radius * 2.0);
        *vis = visibility;
    }
    for (mut node, mut vis) in &mut knob {
        node.left = Val::Px(joystick.knob.x - knob_radius);
        node.top = Val::Px(joystick.knob.y - knob_radius);
        node.width = Val::Px(knob_radius * 2.0);
        node.height = Val::Px(knob_radius * 2.0);
        *vis = visibility;
    }
}

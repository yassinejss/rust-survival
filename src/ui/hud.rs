use bevy::prelude::*;

use crate::survival::{Inventory, Toast, Vitals};
use crate::world::{ChunkViewer, LoadedChunks};

#[derive(Component)]
pub struct DebugText;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum VitalBar {
    Health,
    Hunger,
    Thirst,
    Stamina,
}

#[derive(Component)]
pub struct InventoryText;

#[derive(Component)]
pub struct ToastText;

pub fn setup_hud(mut commands: Commands) {
    // Debug overlay (fps, position, loaded chunks). Survival bars arrive in Milestone 2.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(24.0),
            top: Val::Px(12.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::WHITE),
        DebugText,
    ));

    // Vitals bars (under the debug line, top-left).
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(24.0),
            top: Val::Px(40.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            for (bar, color) in [
                (VitalBar::Health, Color::srgb(0.80, 0.20, 0.20)),
                (VitalBar::Hunger, Color::srgb(0.85, 0.55, 0.15)),
                (VitalBar::Thirst, Color::srgb(0.20, 0.55, 0.90)),
                (VitalBar::Stamina, Color::srgb(0.85, 0.85, 0.25)),
            ] {
                p.spawn((
                    Node {
                        width: Val::Px(140.0),
                        height: Val::Px(10.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                ))
                .with_children(|b| {
                    b.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(color),
                        bar,
                    ));
                });
            }
        });

    // Inventory counts (top-right).
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(24.0),
            top: Val::Px(12.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::WHITE),
        InventoryText,
    ));

    // Short messages ("+4 wood", "You died").
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            top: Val::Percent(70.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont {
                    font_size: 20.0,
                    ..default()
                },
                TextColor(Color::WHITE),
                ToastText,
            ));
        });

    // Crosshair.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(4.0),
            height: Val::Px(4.0),
            margin: UiRect::all(Val::Px(-2.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
    ));
}

pub fn update_debug_text(
    time: Res<Time>,
    loaded: Res<LoadedChunks>,
    viewer: Query<&Transform, With<ChunkViewer>>,
    mut text: Query<&mut Text, With<DebugText>>,
    mut elapsed: Local<f32>,
    mut smoothed_fps: Local<f32>,
) {
    let fps = 1.0 / time.delta_secs().max(1e-4);
    *smoothed_fps = if *smoothed_fps == 0.0 {
        fps
    } else {
        *smoothed_fps * 0.95 + fps * 0.05
    };
    *elapsed += time.delta_secs();
    if *elapsed < 0.25 {
        return;
    }
    *elapsed = 0.0;

    let (Ok(tf), Ok(mut text)) = (viewer.single(), text.single_mut()) else {
        return;
    };
    text.0 = format!(
        "{:.0} fps | chunks {} | x {:.0} y {:.0} z {:.0}",
        *smoothed_fps,
        loaded.map.len(),
        tf.translation.x,
        tf.translation.y,
        tf.translation.z
    );
}

pub fn update_vitals_hud(
    vitals: Res<Vitals>,
    inventory: Res<Inventory>,
    mut bars: Query<(&VitalBar, &mut Node)>,
    mut text: Query<&mut Text, With<InventoryText>>,
) {
    for (bar, mut node) in &mut bars {
        let value = match bar {
            VitalBar::Health => vitals.health,
            VitalBar::Hunger => vitals.hunger,
            VitalBar::Thirst => vitals.thirst,
            VitalBar::Stamina => vitals.stamina,
        };
        let width = Val::Percent(value.clamp(0.0, 100.0));
        if node.width != width {
            node.width = width;
        }
    }
    let line = format!(
        "Wood {}  Stone {}  Berries {}",
        inventory.wood, inventory.stone, inventory.food
    );
    for mut t in &mut text {
        if t.0 != line {
            t.0 = line.clone();
        }
    }
}

pub fn update_toast_text(toast: Res<Toast>, mut text: Query<&mut Text, With<ToastText>>) {
    let shown = if toast.timer > 0.0 { toast.text.as_str() } else { "" };
    for mut t in &mut text {
        if t.0 != shown {
            t.0 = shown.to_string();
        }
    }
}

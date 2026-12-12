//! Settings screen shown over the main menu or the pause menu. Every row
//! changes a real setting (and is saved): graphics preset, render distance,
//! FPS cap (frame limiter), sun shadows, adaptive quality, look sensitivity.

use bevy::prelude::*;
use bevy::ui::{FlexWrap, FocusPolicy};

use crate::settings::GameSettings;

const NORMAL: Color = Color::srgba(0.13, 0.12, 0.11, 0.95);
const HOVER: Color = Color::srgba(0.50, 0.22, 0.08, 0.95);
const PRESSED: Color = Color::srgba(0.80, 0.33, 0.10, 1.00);
const ACCENT: Color = Color::srgb(0.80, 0.33, 0.10);

#[derive(Resource, Default)]
pub struct SettingsOpen(pub bool);

pub fn settings_closed(open: Res<SettingsOpen>) -> bool {
    !open.0
}

#[derive(Component)]
struct SettingsRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum SettingId {
    Preset,
    Chunks,
    Fps,
    Shadows,
    Adaptive,
    Sensitivity,
    Back,
}

#[derive(Component)]
struct SettingText(SettingId);

fn on_off(v: bool) -> &'static str {
    if v {
        "ON"
    } else {
        "OFF"
    }
}

fn label(id: SettingId, s: &GameSettings) -> String {
    match id {
        SettingId::Preset => format!("GRAPHICS: {}", s.preset.label()),
        SettingId::Chunks => format!("RENDER DISTANCE: {} CHUNKS", s.view_distance_chunks),
        SettingId::Fps => format!("FPS LIMIT: {}", s.fps_limit),
        SettingId::Shadows => format!("SHADOWS: {}", on_off(s.shadows)),
        SettingId::Adaptive => format!("ADAPTIVE QUALITY: {}", on_off(s.adaptive_quality)),
        SettingId::Sensitivity => format!("LOOK SENSITIVITY: {:.2}x", s.look_sensitivity),
        SettingId::Back => "BACK".to_string(),
    }
}

pub struct SettingsMenuPlugin;

impl Plugin for SettingsMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SettingsOpen>()
            .add_systems(Update, (overlay, settings_buttons));
    }
}

fn overlay(
    mut commands: Commands,
    open: Res<SettingsOpen>,
    settings: Res<GameSettings>,
    roots: Query<Entity, With<SettingsRoot>>,
) {
    if !open.is_changed() {
        return;
    }
    if !open.0 {
        for entity in &roots {
            commands.entity(entity).despawn();
        }
        return;
    }
    if !roots.is_empty() {
        return;
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.94)),
            FocusPolicy::Block,
            SettingsRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("SETTINGS"),
                TextFont {
                    font_size: 34.0,
                    ..default()
                },
                TextColor(ACCENT),
            ));
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                width: Val::Percent(90.0),
                max_width: Val::Px(760.0),
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|grid| {
                for id in [
                    SettingId::Preset,
                    SettingId::Chunks,
                    SettingId::Fps,
                    SettingId::Shadows,
                    SettingId::Adaptive,
                    SettingId::Sensitivity,
                ] {
                    grid.spawn((
                        Node {
                            width: Val::Px(360.0),
                            height: Val::Px(52.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(NORMAL),
                        BorderColor(Color::srgb(0.35, 0.18, 0.08)),
                        BorderRadius::all(Val::Px(4.0)),
                        Button,
                        id,
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(label(id, &settings)),
                            TextFont {
                                font_size: 18.0,
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            SettingText(id),
                        ));
                    });
                }
            });
            root.spawn((
                Node {
                    width: Val::Px(240.0),
                    height: Val::Px(52.0),
                    margin: UiRect::top(Val::Px(8.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(NORMAL),
                BorderColor(Color::srgb(0.35, 0.18, 0.08)),
                BorderRadius::all(Val::Px(4.0)),
                Button,
                SettingId::Back,
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new("BACK"),
                    TextFont {
                        font_size: 20.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));
            });
        });
}

#[allow(clippy::type_complexity)]
fn settings_buttons(
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: Query<(&Interaction, &SettingId, &mut BackgroundColor), Changed<Interaction>>,
    mut settings: ResMut<GameSettings>,
    mut open: ResMut<SettingsOpen>,
    mut texts: Query<(&mut Text, &SettingText)>,
) {
    if !open.0 {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        open.0 = false;
        return;
    }
    for (interaction, id, mut background) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                background.0 = PRESSED;
                match id {
                    SettingId::Preset => {
                        let preset = settings.preset.next();
                        settings.apply_preset(preset);
                    }
                    SettingId::Chunks => settings.cycle_view_distance(),
                    SettingId::Fps => settings.cycle_fps_limit(),
                    SettingId::Shadows => settings.shadows = !settings.shadows,
                    SettingId::Adaptive => settings.adaptive_quality = !settings.adaptive_quality,
                    SettingId::Sensitivity => settings.cycle_sensitivity(),
                    SettingId::Back => open.0 = false,
                }
                for (mut text, row) in &mut texts {
                    text.0 = label(row.0, &settings);
                }
            }
            Interaction::Hovered => background.0 = HOVER,
            Interaction::None => background.0 = NORMAL,
        }
    }
}

//! Main menu: the live world is the background (slow camera orbit), with a
//! PLAY / GRAPHICS / QUIT panel on top. Every button does what it says.

use bevy::prelude::*;

use crate::settings::GameSettings;
use crate::state::AppState;
use crate::world::terrain::{self, SEA_LEVEL};

const NORMAL: Color = Color::srgba(0.10, 0.10, 0.10, 0.80);
const HOVER: Color = Color::srgba(0.55, 0.22, 0.08, 0.90);
const PRESSED: Color = Color::srgba(0.80, 0.33, 0.10, 1.00);

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct GraphicsLabel;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Play,
    Graphics,
    Quit,
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Menu), spawn_menu)
            .add_systems(OnExit(AppState::Menu), despawn_menu)
            .add_systems(
                Update,
                (menu_buttons, menu_camera).run_if(in_state(AppState::Menu)),
            );
    }
}

fn button_node() -> Node {
    Node {
        width: Val::Px(300.0),
        height: Val::Px(54.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn spawn_menu(mut commands: Commands, settings: Res<GameSettings>) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.30)),
            MenuRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("RUSTSURVIVAL"),
                TextFont {
                    font_size: 58.0,
                    ..default()
                },
                TextColor(Color::srgb(0.90, 0.38, 0.14)),
            ));
            p.spawn((
                Text::new(concat!("v", env!("CARGO_PKG_VERSION"))),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                TextColor(Color::srgb(0.8, 0.8, 0.8)),
            ));

            p.spawn((
                button_node(),
                BackgroundColor(NORMAL),
                BorderRadius::all(Val::Px(6.0)),
                Button,
                MenuAction::Play,
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new("PLAY"),
                    TextFont {
                        font_size: 24.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));
            });

            p.spawn((
                button_node(),
                BackgroundColor(NORMAL),
                BorderRadius::all(Val::Px(6.0)),
                Button,
                MenuAction::Graphics,
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new(format!("GRAPHICS: {}", settings.preset.label())),
                    TextFont {
                        font_size: 20.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    GraphicsLabel,
                ));
            });

            p.spawn((
                button_node(),
                BackgroundColor(NORMAL),
                BorderRadius::all(Val::Px(6.0)),
                Button,
                MenuAction::Quit,
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new("QUIT"),
                    TextFont {
                        font_size: 24.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));
            });
        });
}

fn despawn_menu(mut commands: Commands, roots: Query<Entity, With<MenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

#[allow(clippy::type_complexity)]
fn menu_buttons(
    mut buttons: Query<
        (&Interaction, &MenuAction, &mut BackgroundColor),
        Changed<Interaction>,
    >,
    mut next: ResMut<NextState<AppState>>,
    mut settings: ResMut<GameSettings>,
    mut label: Query<&mut Text, With<GraphicsLabel>>,
    mut exit: EventWriter<AppExit>,
) {
    for (interaction, action, mut background) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                background.0 = PRESSED;
                match action {
                    MenuAction::Play => next.set(AppState::Playing),
                    MenuAction::Graphics => {
                        let preset = settings.preset.next();
                        settings.apply_preset(preset);
                        for mut text in &mut label {
                            text.0 = format!("GRAPHICS: {}", preset.label());
                        }
                    }
                    MenuAction::Quit => {
                        exit.write(AppExit::Success);
                    }
                }
            }
            Interaction::Hovered => background.0 = HOVER,
            Interaction::None => background.0 = NORMAL,
        }
    }
}

/// Slowly circles the spawn area; chunks stream around the camera as usual.
fn menu_camera(
    time: Res<Time>,
    mut camera: Query<&mut Transform, With<Camera3d>>,
    mut center: Local<Option<Vec2>>,
) {
    let Ok(mut tf) = camera.single_mut() else {
        return;
    };
    let c = *center.get_or_insert_with(|| {
        let (x, z) = terrain::find_spawn();
        Vec2::new(x, z)
    });
    let angle = time.elapsed_secs() * 0.08;
    let pos = c + Vec2::new(angle.cos(), angle.sin()) * 45.0;
    let height = terrain::ground_height(pos.x, pos.y).max(SEA_LEVEL) + 14.0;
    let target = Vec3::new(c.x, terrain::ground_height(c.x, c.y) + 4.0, c.y);
    *tf = Transform::from_xyz(pos.x, height, pos.y).looking_at(target, Vec3::Y);
}

//! Main menu (live world background) and the pause menu. Every button works:
//! CONTINUE loads the save, PLAY starts fresh, GRAPHICS cycles the preset,
//! RENDER DISTANCE cycles the chunk radius, QUIT exits; in the pause menu
//! RESUME / SAVE / SAVE & QUIT.

use std::{f32::consts::PI, time::Duration};

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

use crate::building::Structures;
use crate::inventory::Inventory;
use crate::player::Player;
use crate::save;
use crate::settings_menu::{settings_closed, SettingsOpen};
use crate::state::AppState;
use crate::survival::{Toast, Vitals};
use crate::world::terrain::{self, SEA_LEVEL};

const NORMAL: Color = Color::srgba(0.10, 0.10, 0.10, 0.80);
const HOVER: Color = Color::srgba(0.55, 0.22, 0.08, 0.90);
const PRESSED: Color = Color::srgba(0.80, 0.33, 0.10, 1.00);

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct PauseRoot;

#[derive(Component)]
struct MenuCharacter;

#[derive(Resource)]
struct MenuAnimation {
    graph: Handle<AnimationGraph>,
    idle: AnimationNodeIndex,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Play,
    Continue,
    Settings,
    Quit,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PauseAction {
    Resume,
    Settings,
    Save,
    SaveQuit,
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Menu), spawn_menu)
            .add_systems(OnExit(AppState::Menu), despawn_menu)
            .add_systems(OnEnter(AppState::Paused), spawn_pause)
            .add_systems(OnExit(AppState::Paused), despawn_pause)
            .add_systems(
                Update,
                (
                    menu_buttons.run_if(settings_closed),
                    menu_camera,
                    setup_menu_animation,
                )
                    .run_if(in_state(AppState::Menu)),
            )
            .add_systems(
                Update,
                pause_buttons
                    .run_if(in_state(AppState::Paused))
                    .run_if(settings_closed),
            );
    }
}

fn button_node() -> Node {
    Node {
        width: Val::Px(300.0),
        height: Val::Px(50.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn column_node() -> Node {
    Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        row_gap: Val::Px(10.0),
        ..default()
    }
}

fn menu_column_node() -> Node {
    Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        padding: UiRect::left(Val::Percent(8.0)),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::FlexStart,
        row_gap: Val::Px(10.0),
        ..default()
    }
}

fn spawn_menu(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let can_continue = save::save_exists();
    commands
        .spawn((
            menu_column_node(),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.30)),
            MenuRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("RUSTSURVIVAL"),
                TextFont {
                    font_size: 54.0,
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

            let mut entries: Vec<(MenuAction, &str)> = Vec::new();
            if can_continue {
                entries.push((MenuAction::Continue, "CONTINUE"));
            }
            entries.push((MenuAction::Play, "NEW GAME"));
            entries.push((MenuAction::Settings, "SETTINGS"));
            entries.push((MenuAction::Quit, "QUIT"));

            for (action, text) in entries {
                p.spawn((
                    button_node(),
                    BackgroundColor(NORMAL),
                    BorderRadius::all(Val::Px(6.0)),
                    Button,
                    action,
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new(text),
                        TextFont {
                            font_size: 20.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });
            }
        });

    let character_asset = "models/characters/tiao.glb";
    let idle_clip = asset_server.load(GltfAssetLabel::Animation(6).from_asset(character_asset));
    let (graph, nodes) = AnimationGraph::from_clips([idle_clip]);
    commands.insert_resource(MenuAnimation {
        graph: graphs.add(graph),
        idle: nodes[0],
    });
    let (x, z) = terrain::find_spawn();
    commands.spawn((
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(character_asset))),
        Transform::from_xyz(x, terrain::ground_height(x, z), z)
            .with_rotation(Quat::from_rotation_y(PI)),
        Visibility::default(),
        MenuCharacter,
    ));
}

fn despawn_menu(
    mut commands: Commands,
    roots: Query<Entity, With<MenuRoot>>,
    characters: Query<Entity, With<MenuCharacter>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    for entity in &characters {
        commands.entity(entity).despawn_related::<Children>();
        commands.entity(entity).despawn();
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn menu_buttons(
    mut buttons: Query<(&Interaction, &MenuAction, &mut BackgroundColor), Changed<Interaction>>,
    mut next: ResMut<NextState<AppState>>,
    mut open: ResMut<SettingsOpen>,
    mut request: ResMut<save::LoadRequest>,
    mut exit: EventWriter<AppExit>,
) {
    for (interaction, action, mut background) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                background.0 = PRESSED;
                match action {
                    MenuAction::Play => {
                        request.0 = None;
                        next.set(AppState::Playing);
                    }
                    MenuAction::Continue => {
                        request.0 = save::read_save();
                        next.set(AppState::Playing);
                    }
                    MenuAction::Settings => open.0 = true,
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
    mut camera: Query<&mut Transform, (With<Camera3d>, Without<MenuCharacter>)>,
    mut characters: Query<&mut Transform, With<MenuCharacter>>,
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
    let pos = c + Vec2::new(angle.cos(), angle.sin()) * 8.0;
    let height = terrain::ground_height(pos.x, pos.y).max(SEA_LEVEL) + 4.0;
    let target = Vec3::new(c.x, terrain::ground_height(c.x, c.y) + 1.0, c.y);
    *tf = Transform::from_xyz(pos.x, height, pos.y).looking_at(target, Vec3::Y);
    for mut character in &mut characters {
        character.rotation = Quat::from_rotation_y(PI / 2.0 - angle);
    }
}

fn setup_menu_animation(
    mut commands: Commands,
    animation: Option<Res<MenuAnimation>>,
    mut players: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
) {
    let Some(animation) = animation else {
        return;
    };
    for (entity, mut player) in &mut players {
        let mut transitions = AnimationTransitions::new();
        transitions
            .play(&mut player, animation.idle, Duration::ZERO)
            .repeat();
        commands
            .entity(entity)
            .insert((AnimationGraphHandle(animation.graph.clone()), transitions));
    }
}

fn spawn_pause(mut commands: Commands) {
    commands
        .spawn((
            column_node(),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            PauseRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("PAUSED"),
                TextFont {
                    font_size: 40.0,
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            for (action, text) in [
                (PauseAction::Resume, "RESUME"),
                (PauseAction::Settings, "SETTINGS"),
                (PauseAction::Save, "SAVE GAME"),
                (PauseAction::SaveQuit, "SAVE & QUIT"),
            ] {
                p.spawn((
                    button_node(),
                    BackgroundColor(NORMAL),
                    BorderRadius::all(Val::Px(6.0)),
                    Button,
                    action,
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new(text),
                        TextFont {
                            font_size: 20.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });
            }
        });
}

fn despawn_pause(mut commands: Commands, roots: Query<Entity, With<PauseRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn pause_buttons(
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: Query<(&Interaction, &PauseAction, &mut BackgroundColor), Changed<Interaction>>,
    mut next: ResMut<NextState<AppState>>,
    vitals: Res<Vitals>,
    inventory: Res<Inventory>,
    structures: Res<Structures>,
    player: Query<&Player>,
    mut toast: ResMut<Toast>,
    mut exit: EventWriter<AppExit>,
    mut open: ResMut<SettingsOpen>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(AppState::Playing);
    }
    for (interaction, action, mut background) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                background.0 = PRESSED;
                match action {
                    PauseAction::Resume => next.set(AppState::Playing),
                    PauseAction::Settings => open.0 = true,
                    PauseAction::Save => {
                        save::save_now(&player, &vitals, &inventory, &structures, &mut toast)
                    }
                    PauseAction::SaveQuit => {
                        save::save_now(&player, &vitals, &inventory, &structures, &mut toast);
                        exit.write(AppExit::Success);
                    }
                }
            }
            Interaction::Hovered => background.0 = HOVER,
            Interaction::None => background.0 = NORMAL,
        }
    }
}

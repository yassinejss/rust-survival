//! A deterministic regional map, rendered from the same procedural terrain as
//! the streamed world.

use bevy::prelude::*;
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::player::Player;
use crate::world::terrain::{self, SEA_LEVEL};

const MAP_PIXELS: u32 = 160;
const MAP_WIDTH: f32 = 960.0;
const RECENTER_DISTANCE: f32 = 120.0;

#[derive(Resource, Default)]
pub struct MapState {
    pub open: bool,
}

#[derive(Resource)]
pub(super) struct MapTexture {
    handle: Handle<Image>,
    center: Vec2,
}

#[derive(Component)]
pub(super) struct MiniMapRoot;

#[derive(Component)]
pub(super) struct FullMapRoot;

#[derive(Component)]
pub(super) struct MapMarker;

#[derive(Component)]
pub(super) struct MapCloseButton;

fn map_pixels(center: Vec2) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((MAP_PIXELS * MAP_PIXELS * 4) as usize);
    let meters_per_pixel = MAP_WIDTH / MAP_PIXELS as f32;
    for y in 0..MAP_PIXELS {
        for x in 0..MAP_PIXELS {
            let world_x = center.x + (x as f32 + 0.5 - MAP_PIXELS as f32 * 0.5) * meters_per_pixel;
            let world_z = center.y + (MAP_PIXELS as f32 * 0.5 - y as f32 - 0.5) * meters_per_pixel;
            let height = terrain::height_at(world_x, world_z);
            let color = if height < SEA_LEVEL {
                [0.10, 0.30, 0.40]
            } else {
                terrain::surface_color(height, 0.0, world_x, world_z)
            };
            pixels.extend(color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0) as u8));
            pixels.push(255);
        }
    }
    pixels
}

fn map_image(center: Vec2) -> Image {
    Image::new(
        Extent3d {
            width: MAP_PIXELS,
            height: MAP_PIXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        map_pixels(center),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

fn map_marker_position(position: Vec2, center: Vec2) -> Vec2 {
    let relative = (position - center) / MAP_WIDTH + Vec2::splat(0.5);
    Vec2::new(
        relative.x.clamp(0.0, 1.0),
        (1.0 - relative.y).clamp(0.0, 1.0),
    )
}

fn marker_node(size: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        top: Val::Percent(50.0),
        width: Val::Px(size),
        height: Val::Px(size),
        margin: UiRect::all(Val::Px(-size * 0.5)),
        ..default()
    }
}

pub fn setup_map(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    players: Query<&Player>,
) {
    let center = players
        .single()
        .map(|player| Vec2::new(player.feet.x, player.feet.z))
        .unwrap_or_else(|_| {
            let (x, z) = terrain::find_spawn();
            Vec2::new(x, z)
        });
    let texture = images.add(map_image(center));
    commands.insert_resource(MapTexture {
        handle: texture.clone(),
        center,
    });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(58.0),
                right: Val::Px(16.0),
                width: Val::Px(150.0),
                height: Val::Px(150.0),
                padding: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.04, 0.85)),
            BorderRadius::all(Val::Px(6.0)),
            Visibility::Inherited,
            MiniMapRoot,
        ))
        .with_children(|parent| {
            parent.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                ImageNode::new(texture.clone()),
            ));
            parent.spawn((
                marker_node(8.0),
                BackgroundColor(Color::srgb(0.95, 0.25, 0.08)),
                MapMarker,
            ));
        });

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
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.025, 0.025, 0.94)),
            FullMapRoot,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("LOCAL WORLD MAP"),
                TextFont {
                    font_size: 26.0,
                    ..default()
                },
                TextColor(Color::srgb(0.88, 0.70, 0.43)),
            ));
            parent
                .spawn(Node {
                    position_type: PositionType::Relative,
                    width: Val::Percent(82.0),
                    height: Val::Percent(78.0),
                    ..default()
                })
                .with_children(|map| {
                    map.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        ImageNode::new(texture),
                    ));
                    map.spawn((
                        marker_node(12.0),
                        BackgroundColor(Color::srgb(0.95, 0.25, 0.08)),
                        MapMarker,
                    ));
                });
            parent
                .spawn((
                    Node {
                        width: Val::Px(180.0),
                        height: Val::Px(42.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.35, 0.18, 0.08, 0.95)),
                    Button,
                    MapCloseButton,
                ))
                .with_children(|button| {
                    button.spawn((
                        Text::new("CLOSE MAP  [M]"),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });
        });
}

pub(super) fn update_map(
    input: Res<crate::player::input::PlayerInput>,
    player: Query<&Player>,
    mut state: ResMut<MapState>,
    mut texture: ResMut<MapTexture>,
    mut images: ResMut<Assets<Image>>,
    mut map_nodes: Query<&mut Node, (With<FullMapRoot>, Without<MiniMapRoot>)>,
    mut markers: Query<&mut Node, (With<MapMarker>, Without<FullMapRoot>)>,
    mut minimaps: Query<&mut Visibility, (With<MiniMapRoot>, Without<FullMapRoot>)>,
    close_buttons: Query<&Interaction, (With<MapCloseButton>, Changed<Interaction>)>,
    time: Res<Time>,
    mut toggle_was_pressed: Local<bool>,
    mut refresh_timer: Local<f32>,
) {
    if input.map && !*toggle_was_pressed {
        state.open = !state.open;
    }
    if close_buttons
        .iter()
        .any(|interaction| *interaction == Interaction::Pressed)
    {
        state.open = false;
    }
    *toggle_was_pressed = input.map;

    let display = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut map_nodes {
        if node.display != display {
            node.display = display;
        }
    }
    for mut visibility in &mut minimaps {
        *visibility = if state.open {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }

    let Ok(player) = player.single() else {
        return;
    };
    let position = Vec2::new(player.feet.x, player.feet.z);
    let marker = map_marker_position(position, texture.center);
    let marker_x = Val::Percent(marker.x * 100.0);
    let marker_y = Val::Percent(marker.y * 100.0);
    for mut node in &mut markers {
        if node.left != marker_x {
            node.left = marker_x;
        }
        if node.top != marker_y {
            node.top = marker_y;
        }
    }

    *refresh_timer += time.delta_secs();
    if *refresh_timer < 0.5 {
        return;
    }
    *refresh_timer = 0.0;
    if position.distance(texture.center) < RECENTER_DISTANCE {
        return;
    }
    texture.center = position;
    if let Some(image) = images.get_mut(&texture.handle) {
        image.data = Some(map_pixels(position));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_marker_is_centered_and_tracks_world_coordinates() {
        let center = Vec2::new(120.0, -80.0);
        assert_eq!(map_marker_position(center, center), Vec2::splat(0.5));
        assert!(map_marker_position(center + Vec2::X * 100.0, center).x > 0.5);
        assert!(map_marker_position(center - Vec2::Y * 100.0, center).y > 0.5);
    }
}

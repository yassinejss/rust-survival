//! World streaming: keeps a disc of chunks loaded around the viewer.

pub mod chunk;
pub mod terrain;

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::gltf::GltfAssetLabel;
#[cfg(has_terrain_texture)]
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::settings::GameSettings;
use chunk::{
    build_chunk_mesh, foliage_for_chunk, props_for_chunk, FoliageKind, PropKind, CHUNK_SIZE,
};

/// Finished chunk meshes uploaded per frame once the world is already populated.
const MAX_CHUNKS_PER_FRAME: usize = 2;
/// Finished chunk meshes uploaded per frame while the world is still empty.
const INITIAL_CHUNK_BURST: usize = 16;
/// Chunk meshes being generated on background threads at the same time.
const MAX_IN_FLIGHT: usize = 6;
const WATER_SIZE: f32 = 6000.0;

/// Marks the entity (the player camera) around which chunks are streamed.
#[derive(Component)]
pub struct ChunkViewer;

#[derive(Component)]
pub struct Chunk {
    pub coord: IVec2,
}

#[derive(Component)]
struct Water;

#[derive(Resource)]
struct TerrainMaterial(Handle<StandardMaterial>);

#[derive(Resource)]
struct WorldModels {
    common_tree: Handle<Scene>,
    pine_tree: Handle<Scene>,
    rock: Handle<Scene>,
    bush: Handle<Scene>,
    grass: Handle<Scene>,
}

#[derive(Resource, Default)]
pub struct LoadedChunks {
    pub map: HashMap<IVec2, Entity>,
}

/// Chunk meshes that are being generated off the main thread.
#[derive(Resource, Default)]
struct PendingChunks {
    tasks: HashMap<IVec2, Task<Mesh>>,
}

pub fn fog_range(view_distance_chunks: i32) -> (f32, f32) {
    let view = view_distance_chunks as f32 * CHUNK_SIZE;
    (view * 0.5, view * 0.95)
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadedChunks>()
            .init_resource::<PendingChunks>()
            .add_systems(Startup, setup_world)
            .add_systems(
                Update,
                (
                    (stream_chunks, collect_chunks).chain(),
                    follow_water,
                    update_fog,
                ),
            );
    }
}

fn setup_world(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    asset_server: Res<AssetServer>,
) {
    commands.insert_resource(WorldModels {
        common_tree: asset_server
            .load(GltfAssetLabel::Scene(0).from_asset("models/world/CommonTree_1.glb")),
        pine_tree: asset_server
            .load(GltfAssetLabel::Scene(0).from_asset("models/world/PineTree_1.glb")),
        rock: asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/world/Rock_1.glb")),
        bush: asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/world/Bush_1.glb")),
        grass: asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/world/Grass.glb")),
    });

    // Vertex colours carry the terrain look, so one white material is shared by all chunks.
    // If `assets/textures/terrain_albedo.png` exists at build time (see
    // scripts/fetch_assets.py), a tiled photo texture is multiplied with the
    // vertex colours; the UVs are world-space, 1 tile per 4 m.
    #[cfg(has_terrain_texture)]
    let terrain_material = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(1.7, 1.7, 1.7),
        base_color_texture: Some(asset_server.load_with_settings(
            "textures/terrain_albedo.png",
            |settings: &mut ImageLoaderSettings| {
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    ..ImageSamplerDescriptor::linear()
                });
            },
        )),
        perceptual_roughness: 1.0,
        reflectance: 0.05,
        ..default()
    });
    #[cfg(not(has_terrain_texture))]
    let terrain_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.05,
        ..default()
    });
    commands.insert_resource(TerrainMaterial(terrain_material));

    // Sun. Shadows are off by default to keep mid-range phones smooth.
    commands.spawn((
        DirectionalLight {
            illuminance: 11_000.0,
            shadows_enabled: false,
            ..default()
        },
        // Only used when the Shadows setting is on: 2 cascades, short range.
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            maximum_distance: 70.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, 0.6, 0.0)),
    ));

    // One big translucent plane that follows the viewer: the ocean and rivers.
    let water_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.04, 0.24, 0.36, 0.72),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.12,
        reflectance: 0.6,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(WATER_SIZE, WATER_SIZE))),
        MeshMaterial3d(water_material),
        Transform::from_xyz(0.0, terrain::SEA_LEVEL, 0.0),
        Water,
    ));
}

fn stream_chunks(
    mut commands: Commands,
    mut loaded: ResMut<LoadedChunks>,
    mut pending: ResMut<PendingChunks>,
    settings: Res<GameSettings>,
    viewer: Query<&Transform, With<ChunkViewer>>,
) {
    let Ok(viewer_tf) = viewer.single() else {
        return;
    };
    let center = IVec2::new(
        (viewer_tf.translation.x / CHUNK_SIZE).floor() as i32,
        (viewer_tf.translation.z / CHUNK_SIZE).floor() as i32,
    );
    let radius = settings.view_distance_chunks;

    // Unload chunks that left the (slightly padded) view radius. Dropping a
    // pending task cancels it.
    let too_far = |c: &IVec2| (*c - center).as_vec2().length() > radius as f32 + 1.5;
    loaded.map.retain(|coord, entity| {
        if too_far(coord) {
            commands.entity(*entity).despawn_related::<Children>();
            commands.entity(*entity).despawn();
            false
        } else {
            true
        }
    });
    pending.tasks.retain(|coord, _| !too_far(coord));

    // Start generating missing chunks (nearest first) on background threads.
    let room = MAX_IN_FLIGHT.saturating_sub(pending.tasks.len());
    if room == 0 {
        return;
    }
    let mut wanted: Vec<IVec2> = Vec::new();
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            let coord = center + IVec2::new(dx, dz);
            if dx * dx + dz * dz <= radius * radius
                && !loaded.map.contains_key(&coord)
                && !pending.tasks.contains_key(&coord)
            {
                wanted.push(coord);
            }
        }
    }
    wanted.sort_by_key(|c| (*c - center).length_squared());

    let pool = AsyncComputeTaskPool::get();
    for coord in wanted.into_iter().take(room) {
        let task = pool.spawn(async move { build_chunk_mesh(coord) });
        pending.tasks.insert(coord, task);
    }
}

/// Moves finished background meshes into the world, a few per frame so the
/// GPU upload never causes a big frame-time spike.
fn collect_chunks(
    mut commands: Commands,
    mut loaded: ResMut<LoadedChunks>,
    mut pending: ResMut<PendingChunks>,
    material: Res<TerrainMaterial>,
    models: Res<WorldModels>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let limit = if loaded.map.is_empty() {
        INITIAL_CHUNK_BURST
    } else {
        MAX_CHUNKS_PER_FRAME
    };

    let mut finished: Vec<(IVec2, Mesh)> = Vec::new();
    for (coord, task) in pending.tasks.iter_mut() {
        if finished.len() >= limit {
            break;
        }
        if let Some(mesh) = block_on(future::poll_once(task)) {
            finished.push((*coord, mesh));
        }
    }

    for (coord, mesh) in finished {
        pending.tasks.remove(&coord);
        let entity = commands
            .spawn((
                Chunk { coord },
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.0.clone()),
                Transform::from_xyz(
                    coord.x as f32 * CHUNK_SIZE,
                    0.0,
                    coord.y as f32 * CHUNK_SIZE,
                ),
            ))
            .id();
        spawn_external_prop_models(&mut commands, entity, coord, &models);
        loaded.map.insert(coord, entity);
    }
}

fn spawn_external_prop_models(
    commands: &mut Commands,
    parent: Entity,
    coord: IVec2,
    models: &WorldModels,
) {
    let origin = Vec2::new(coord.x as f32 * CHUNK_SIZE, coord.y as f32 * CHUNK_SIZE);
    for prop in props_for_chunk(coord)
        .into_iter()
        .filter(|prop| prop.uses_external_model())
    {
        let (scene, scale) = match prop.kind {
            PropKind::Tree => {
                let tree = if (prop.key.0 + prop.key.1).rem_euclid(2) == 0 {
                    &models.common_tree
                } else {
                    &models.pine_tree
                };
                (tree, prop.scale * 3.2)
            }
            PropKind::Rock => (&models.rock, prop.scale),
        };
        let yaw = terrain::hash2(prop.key.0, prop.key.1, terrain::SEED + 77) * TAU;
        let model = commands
            .spawn((
                SceneRoot(scene.clone()),
                Transform {
                    translation: Vec3::new(
                        prop.pos.x - origin.x,
                        prop.pos.y,
                        prop.pos.z - origin.y,
                    ),
                    rotation: Quat::from_rotation_y(yaw),
                    scale: Vec3::splat(scale),
                },
            ))
            .id();
        commands.entity(parent).add_child(model);
    }

    for foliage in foliage_for_chunk(coord) {
        let (scene, scale) = match foliage.kind {
            FoliageKind::Bush => (&models.bush, foliage.scale),
            FoliageKind::Grass => (&models.grass, foliage.scale * 0.65),
        };
        let yaw = terrain::hash2(foliage.key.0, foliage.key.1, terrain::SEED + 55) * TAU;
        let model = commands
            .spawn((
                SceneRoot(scene.clone()),
                Transform {
                    translation: Vec3::new(
                        foliage.pos.x - origin.x,
                        foliage.pos.y,
                        foliage.pos.z - origin.y,
                    ),
                    rotation: Quat::from_rotation_y(yaw),
                    scale: Vec3::splat(scale),
                },
            ))
            .id();
        commands.entity(parent).add_child(model);
    }
}

fn follow_water(
    viewer: Query<&Transform, With<ChunkViewer>>,
    mut water: Query<&mut Transform, (With<Water>, Without<ChunkViewer>)>,
) {
    let (Ok(viewer_tf), Ok(mut water_tf)) = (viewer.single(), water.single_mut()) else {
        return;
    };
    water_tf.translation.x = viewer_tf.translation.x;
    water_tf.translation.z = viewer_tf.translation.z;
}

fn update_fog(settings: Res<GameSettings>, mut fog: Query<&mut DistanceFog>) {
    if !settings.is_changed() {
        return;
    }
    let (start, end) = fog_range(settings.view_distance_chunks);
    for mut f in &mut fog {
        f.falloff = FogFalloff::Linear { start, end };
    }
}

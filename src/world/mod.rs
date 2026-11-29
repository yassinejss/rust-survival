//! World streaming: keeps a disc of chunks loaded around the viewer.

pub mod chunk;
pub mod terrain;

use std::collections::HashMap;

use bevy::prelude::*;

use crate::settings::GameSettings;
use chunk::{build_chunk_mesh, CHUNK_SIZE};

/// Chunks generated per frame once the world is already populated.
const MAX_CHUNKS_PER_FRAME: usize = 2;
/// Chunks generated in the first frame so the player does not start in the void.
const INITIAL_CHUNK_BURST: usize = 16;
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

#[derive(Resource, Default)]
pub struct LoadedChunks {
    pub map: HashMap<IVec2, Entity>,
}

pub fn fog_range(view_distance_chunks: i32) -> (f32, f32) {
    let view = view_distance_chunks as f32 * CHUNK_SIZE;
    (view * 0.5, view * 0.95)
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadedChunks>()
            .add_systems(Startup, setup_world)
            .add_systems(Update, (stream_chunks, follow_water, update_fog));
    }
}

fn setup_world(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // Vertex colours carry the terrain look, so one white material is shared by all chunks.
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
    material: Res<TerrainMaterial>,
    mut meshes: ResMut<Assets<Mesh>>,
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

    // Unload chunks that left the (slightly padded) view radius.
    let too_far: Vec<IVec2> = loaded
        .map
        .keys()
        .filter(|c| (**c - center).as_vec2().length() > radius as f32 + 1.5)
        .copied()
        .collect();
    for coord in too_far {
        if let Some(entity) = loaded.map.remove(&coord) {
            commands.entity(entity).despawn();
        }
    }

    // Load missing chunks, nearest first, with a per-frame budget.
    let mut wanted: Vec<IVec2> = Vec::new();
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            let coord = center + IVec2::new(dx, dz);
            if dx * dx + dz * dz <= radius * radius && !loaded.map.contains_key(&coord) {
                wanted.push(coord);
            }
        }
    }
    wanted.sort_by_key(|c| (*c - center).length_squared());

    let budget = if loaded.map.is_empty() {
        INITIAL_CHUNK_BURST
    } else {
        MAX_CHUNKS_PER_FRAME
    };
    for coord in wanted.into_iter().take(budget) {
        let entity = commands
            .spawn((
                Chunk { coord },
                Mesh3d(meshes.add(build_chunk_mesh(coord))),
                MeshMaterial3d(material.0.clone()),
                Transform::from_xyz(coord.x as f32 * CHUNK_SIZE, 0.0, coord.y as f32 * CHUNK_SIZE),
            ))
            .id();
        loaded.map.insert(coord, entity);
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

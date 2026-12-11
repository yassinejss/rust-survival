//! Chunk meshing. One chunk = one merged mesh (terrain + trees + rocks) and
//! therefore one draw call, instead of one entity per object.

use std::cell::RefCell;
use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::Indices;
use bevy::render::render_resource::PrimitiveTopology;

use super::terrain::{self, CELL_SIZE, SEED};

/// Number of terrain cells along one side of a chunk.
pub const CELLS: usize = 32;
/// Side length of a chunk in metres (`CELLS * CELL_SIZE`).
pub const CHUNK_SIZE: f32 = 64.0;
/// Trees and rocks are placed on a jittered grid of this many cells per side.
const SCATTER_GRID: usize = 9;

/// CPU-side mesh under construction.
#[derive(Default)]
struct MeshData {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

fn to_linear(srgb: [f32; 3]) -> [f32; 4] {
    let c = Color::srgb(srgb[0], srgb[1], srgb[2]).to_linear();
    [c.red, c.green, c.blue, 1.0]
}

impl MeshData {
    fn push_vertex(&mut self, p: Vec3, n: Vec3, srgb: [f32; 3]) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.uvs.push([p.x * 0.25, p.z * 0.25]);
        self.colors.push(to_linear(srgb));
        index
    }

    fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Adds a cone / cylinder / truncated cone standing on `base`.
    /// `r1 == 0.0` makes a cone. `cap` closes the top.
    #[allow(clippy::too_many_arguments)]
    fn add_frustum(
        &mut self,
        base: Vec3,
        r0: f32,
        r1: f32,
        height: f32,
        sides: usize,
        color: [f32; 3],
        cap: bool,
    ) {
        let step = std::f32::consts::TAU / sides as f32;
        let top_center = base + Vec3::Y * height;
        let mut ring_tops: Vec<Vec3> = Vec::with_capacity(sides + 1);

        for s in 0..sides {
            let a0 = s as f32 * step;
            let a1 = (s + 1) as f32 * step;
            let d0 = Vec3::new(a0.cos(), 0.0, a0.sin());
            let d1 = Vec3::new(a1.cos(), 0.0, a1.sin());
            let b0 = base + d0 * r0;
            let b1 = base + d1 * r0;
            let t0 = top_center + d0 * r1;
            let t1 = top_center + d1 * r1;
            ring_tops.push(t0);

            let out = (d0 + d1) * 0.5;
            let n = (b1 - b0).cross(t0 - b0);
            let flip = n.dot(out) < 0.0;
            let n = n.normalize_or_zero() * if flip { -1.0 } else { 1.0 };

            let v0 = self.push_vertex(b0, n, color);
            let v1 = self.push_vertex(b1, n, color);
            let v2 = self.push_vertex(t1, n, color);
            let v3 = self.push_vertex(t0, n, color);
            if flip {
                self.push_tri(v0, v2, v1);
                self.push_tri(v0, v3, v2);
            } else {
                self.push_tri(v0, v1, v2);
                self.push_tri(v0, v2, v3);
            }
        }

        if cap && r1 > 0.0 {
            let center = self.push_vertex(top_center, Vec3::Y, color);
            let ring: Vec<u32> = ring_tops
                .iter()
                .map(|p| self.push_vertex(*p, Vec3::Y, color))
                .collect();
            for s in 0..sides {
                let next = (s + 1) % sides;
                self.push_tri(center, ring[next], ring[s]);
            }
        }
    }

    fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, Default::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

fn add_tree(data: &mut MeshData, base: Vec3, scale: f32, variation: f32) {
    let trunk_h = 2.2 * scale;
    data.add_frustum(
        base,
        0.28 * scale,
        0.2 * scale,
        trunk_h,
        5,
        [0.35, 0.24, 0.14],
        false,
    );
    let lower = [0.10 + 0.06 * variation, 0.28 + 0.10 * variation, 0.11];
    let upper = [0.13 + 0.06 * variation, 0.34 + 0.10 * variation, 0.13];
    data.add_frustum(
        base + Vec3::Y * (trunk_h * 0.6),
        1.9 * scale,
        0.0,
        3.6 * scale,
        6,
        lower,
        false,
    );
    data.add_frustum(
        base + Vec3::Y * (trunk_h * 0.6 + 2.2 * scale),
        1.4 * scale,
        0.0,
        3.2 * scale,
        6,
        upper,
        false,
    );
}

fn add_rock(data: &mut MeshData, base: Vec3, scale: f32, variation: f32) {
    let g = 0.38 + 0.14 * variation;
    data.add_frustum(
        base - Vec3::Y * 0.1,
        1.0 * scale,
        0.5 * scale,
        0.9 * scale,
        5,
        [g, g, g + 0.02],
        true,
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PropKind {
    Tree,
    Rock,
}

/// A tree or rock placed on the global scatter grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub kind: PropKind,
    /// World position at ground level.
    pub pos: Vec3,
    pub scale: f32,
    pub variation: f32,
    /// Global scatter-grid cell; unique per prop.
    pub key: (i32, i32),
}

impl Prop {
    /// Keep detailed glTF scenes sparse so most props stay in the merged mesh.
    pub fn uses_external_model(&self) -> bool {
        self.variation > 0.90
    }
}

/// The prop (if any) in global scatter cell `(gi, gj)`. Purely a function of
/// the cell, so chunk meshing and gameplay (gathering) always agree.
pub fn prop_at(gi: i32, gj: i32) -> Option<Prop> {
    let cell = CHUNK_SIZE / SCATTER_GRID as f32;
    let x = (gi as f32 + 0.15 + 0.7 * terrain::hash2(gi, gj, SEED + 32)) * cell;
    let z = (gj as f32 + 0.15 + 0.7 * terrain::hash2(gi, gj, SEED + 33)) * cell;
    let ground = terrain::ground_height(x, z);
    let slope = terrain::slope_at(x, z);
    let pos = Vec3::new(x, ground, z);

    // Trees: mostly in forest zones, rare elsewhere.
    let forest = terrain::forest_density(x, z);
    let tree_chance = if forest > 0.52 { 0.75 } else { 0.04 };
    if terrain::hash2(gi, gj, SEED + 31) < tree_chance
        && ground > 3.0
        && ground < 38.0
        && slope < 0.6
    {
        return Some(Prop {
            kind: PropKind::Tree,
            pos,
            scale: 0.8 + 0.6 * terrain::hash2(gi, gj, SEED + 34),
            variation: terrain::hash2(gi, gj, SEED + 35),
            key: (gi, gj),
        });
    }

    // Rocks: anywhere above the waterline, more often on slopes.
    let rock_chance = if slope > 0.35 { 0.25 } else { 0.04 };
    if terrain::hash2(gi, gj, SEED + 41) < rock_chance && ground > 0.5 {
        return Some(Prop {
            kind: PropKind::Rock,
            pos,
            scale: 0.6 + 1.4 * terrain::hash2(gi, gj, SEED + 42),
            variation: terrain::hash2(gi, gj, SEED + 43),
            key: (gi, gj),
        });
    }
    None
}

/// Returns the deterministic props assigned to one chunk.
pub fn props_for_chunk(coord: IVec2) -> Vec<Prop> {
    let mut props = Vec::new();
    for j in 0..SCATTER_GRID {
        for i in 0..SCATTER_GRID {
            let gi = coord.x * SCATTER_GRID as i32 + i as i32;
            let gj = coord.y * SCATTER_GRID as i32 + j as i32;
            if let Some(prop) = prop_at(gi, gj) {
                props.push(prop);
            }
        }
    }
    props
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FoliageKind {
    Bush,
    Grass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foliage {
    pub kind: FoliageKind,
    pub pos: Vec3,
    pub scale: f32,
    pub key: (i32, i32),
}

/// Sparse decorative plants share the same global grid across adjacent chunks.
pub fn foliage_for_chunk(coord: IVec2) -> Vec<Foliage> {
    let cell = CHUNK_SIZE / SCATTER_GRID as f32;
    let mut foliage = Vec::new();
    for j in 0..SCATTER_GRID {
        for i in 0..SCATTER_GRID {
            let gi = coord.x * SCATTER_GRID as i32 + i as i32;
            let gj = coord.y * SCATTER_GRID as i32 + j as i32;
            let variation = terrain::hash2(gi, gj, SEED + 51);
            if variation <= 0.985 || prop_at(gi, gj).is_some() {
                continue;
            }
            let x = (gi as f32 + 0.15 + 0.7 * terrain::hash2(gi, gj, SEED + 52)) * cell;
            let z = (gj as f32 + 0.15 + 0.7 * terrain::hash2(gi, gj, SEED + 53)) * cell;
            let ground = terrain::ground_height(x, z);
            if ground < 0.5 || ground > 38.0 || terrain::slope_at(x, z) > 0.6 {
                continue;
            }
            foliage.push(Foliage {
                kind: if variation < 0.993 {
                    FoliageKind::Bush
                } else {
                    FoliageKind::Grass
                },
                pos: Vec3::new(x, ground, z),
                scale: 0.7 + 0.6 * terrain::hash2(gi, gj, SEED + 54),
                key: (gi, gj),
            });
        }
    }
    foliage
}

thread_local! {
    static PROP_CACHE: RefCell<HashMap<(i32, i32), Option<Prop>>> = RefCell::new(HashMap::new());
}

/// `prop_at` with a small per-thread cache, for the per-frame gameplay queries
/// (collision, gathering) that look at the same few cells every frame.
fn prop_cached(gi: i32, gj: i32) -> Option<Prop> {
    PROP_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 2048 {
            cache.clear();
        }
        *cache.entry((gi, gj)).or_insert_with(|| prop_at(gi, gj))
    })
}

/// Closest prop within `reach` metres (horizontal) of `pos` that is in front
/// of the player (`facing` is a unit vector on the XZ plane).
pub fn find_prop(pos: Vec3, facing: Vec3, reach: f32) -> Option<Prop> {
    let cell = CHUNK_SIZE / SCATTER_GRID as f32;
    let ci = (pos.x / cell).floor() as i32;
    let cj = (pos.z / cell).floor() as i32;
    let mut best: Option<(f32, Prop)> = None;
    for gj in (cj - 1)..=(cj + 1) {
        for gi in (ci - 1)..=(ci + 1) {
            let Some(prop) = prop_cached(gi, gj) else {
                continue;
            };
            let d = Vec3::new(prop.pos.x - pos.x, 0.0, prop.pos.z - pos.z);
            let dist = d.length();
            if dist > reach + 0.5 * prop.scale {
                continue;
            }
            if dist > 0.5 && d.normalize().dot(facing) < 0.5 {
                continue;
            }
            if best.map_or(true, |(b, _)| dist < b) {
                best = Some((dist, prop));
            }
        }
    }
    best.map(|(_, prop)| prop)
}

/// Pushes a standing player (circle of `radius` at `pos`) out of trees and
/// rocks. Rocks can be jumped onto/over once the feet are above them.
pub fn push_out_of_props(mut pos: Vec3, radius: f32) -> Vec3 {
    let cell = CHUNK_SIZE / SCATTER_GRID as f32;
    let ci = (pos.x / cell).floor() as i32;
    let cj = (pos.z / cell).floor() as i32;
    for gj in (cj - 1)..=(cj + 1) {
        for gi in (ci - 1)..=(ci + 1) {
            let Some(prop) = prop_cached(gi, gj) else {
                continue;
            };
            let (collider_radius, height) = match prop.kind {
                PropKind::Tree => (0.35 * prop.scale, 100.0),
                PropKind::Rock => (0.85 * prop.scale, 0.8 * prop.scale),
            };
            if pos.y > prop.pos.y + height {
                continue;
            }
            let d = Vec2::new(pos.x - prop.pos.x, pos.z - prop.pos.z);
            let min_dist = collider_radius + radius;
            let dist = d.length();
            if dist < min_dist {
                let dir = if dist > 1e-4 { d / dist } else { Vec2::X };
                pos.x = prop.pos.x + dir.x * min_dist;
                pos.z = prop.pos.z + dir.y * min_dist;
            }
        }
    }
    pos
}

/// Scatters trees and rocks over a chunk.
fn scatter_props(data: &mut MeshData, coord: IVec2, origin: Vec2) {
    for prop in props_for_chunk(coord) {
        if prop.uses_external_model() {
            continue;
        }
        let local = Vec3::new(prop.pos.x - origin.x, prop.pos.y, prop.pos.z - origin.y);
        match prop.kind {
            PropKind::Tree => add_tree(data, local - Vec3::Y * 0.15, prop.scale, prop.variation),
            PropKind::Rock => add_rock(data, local, prop.scale, prop.variation),
        }
    }
}

/// Builds the render mesh for the chunk at `coord`. Vertex positions are local
/// to the chunk origin; place the entity at `coord * CHUNK_SIZE`.
pub fn build_chunk_mesh(coord: IVec2) -> Mesh {
    let origin = Vec2::new(coord.x as f32 * CHUNK_SIZE, coord.y as f32 * CHUNK_SIZE);
    let verts = CELLS + 1;
    let samples = CELLS + 3; // one extra ring so normals at the border match the neighbours

    let mut heights = vec![0.0_f32; samples * samples];
    for j in 0..samples {
        for i in 0..samples {
            let wx = origin.x + (i as f32 - 1.0) * CELL_SIZE;
            let wz = origin.y + (j as f32 - 1.0) * CELL_SIZE;
            heights[j * samples + i] = terrain::height_at(wx, wz);
        }
    }
    let h = |i: isize, j: isize| heights[((j + 1) as usize) * samples + (i + 1) as usize];

    let mut data = MeshData::default();
    for j in 0..verts {
        for i in 0..verts {
            let (ii, jj) = (i as isize, j as isize);
            let height = h(ii, jj);
            let normal = Vec3::new(
                h(ii - 1, jj) - h(ii + 1, jj),
                2.0 * CELL_SIZE,
                h(ii, jj - 1) - h(ii, jj + 1),
            )
            .normalize();
            let wx = origin.x + i as f32 * CELL_SIZE;
            let wz = origin.y + j as f32 * CELL_SIZE;
            let color = terrain::surface_color(height, 1.0 - normal.y, wx, wz);
            data.push_vertex(
                Vec3::new(i as f32 * CELL_SIZE, height, j as f32 * CELL_SIZE),
                normal,
                color,
            );
        }
    }

    // Two triangles per cell, split along the +X/+Z diagonal. This must stay in
    // sync with `terrain::ground_height`.
    for j in 0..CELLS {
        for i in 0..CELLS {
            let a = (j * verts + i) as u32;
            let b = a + 1;
            let c = a + verts as u32;
            let d = c + 1;
            data.push_tri(a, c, b);
            data.push_tri(b, c, d);
        }
    }

    scatter_props(&mut data, coord, origin);
    data.into_mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_size_matches_cells() {
        assert_eq!(CHUNK_SIZE, CELLS as f32 * CELL_SIZE);
    }

    #[test]
    fn chunk_mesh_contains_terrain_grid() {
        let mesh = build_chunk_mesh(IVec2::new(0, 0));
        assert!(mesh.count_vertices() >= (CELLS + 1) * (CELLS + 1));
    }

    #[test]
    fn chunk_props_match_deterministic_global_lookup() {
        let coord = IVec2::new(-3, 4);
        let props = props_for_chunk(coord);
        assert_eq!(props, props_for_chunk(coord));
        for prop in props {
            assert_eq!(Some(prop), prop_at(prop.key.0, prop.key.1));
        }
    }

    #[test]
    fn decorative_foliage_is_deterministic() {
        let coord = IVec2::new(7, -2);
        assert_eq!(foliage_for_chunk(coord), foliage_for_chunk(coord));
    }
}

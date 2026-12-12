//! Procedural terrain. Everything here is a pure function of world position
//! (and a constant seed) and uses only `std`, so chunks can be generated in any
//! order and the player collision can query the exact same surface the mesh uses.

use std::f32::consts::TAU;

pub const SEED: u32 = 1337;
pub const SEA_LEVEL: f32 = 0.0;
/// Distance between terrain vertices in metres. Chunk meshes are aligned to this grid.
pub const CELL_SIZE: f32 = 2.0;

/// Deterministic hash of an integer lattice point to `[0, 1)`.
pub fn hash2(ix: i32, iz: i32, seed: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x85EB_CA6B)
        ^ (iz as u32).wrapping_mul(0xC2B2_AE35)
        ^ seed.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

pub fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

/// Smooth value noise in `[0, 1]`.
pub fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let x0 = x.floor();
    let z0 = z.floor();
    let fx = x - x0;
    let fz = z - z0;
    let (ix, iz) = (x0 as i32, z0 as i32);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sz = fz * fz * (3.0 - 2.0 * fz);
    let a = hash2(ix, iz, seed);
    let b = hash2(ix + 1, iz, seed);
    let c = hash2(ix, iz + 1, seed);
    let d = hash2(ix + 1, iz + 1, seed);
    let top = lerp(a, b, sx);
    let bottom = lerp(c, d, sx);
    lerp(top, bottom, sz)
}

/// Fractal Brownian motion, normalised to roughly `[0, 1]`.
pub fn fbm(mut x: f32, mut z: f32, seed: u32, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amplitude = 0.5;
    let mut norm = 0.0;
    for octave in 0..octaves {
        sum += amplitude * value_noise(x, z, seed.wrapping_add(octave * 101));
        norm += amplitude;
        x = x * 2.03 + 17.1;
        z = z * 2.03 - 9.7;
        amplitude *= 0.5;
    }
    sum / norm
}

/// Terrain height (metres above sea level) at a world position.
pub fn height_at(x: f32, z: f32) -> f32 {
    let continent = fbm(x * 0.0022, z * 0.0022, SEED, 4);
    let hills = fbm(x * 0.011, z * 0.011, SEED + 7, 4);

    let mut h = (continent - 0.48) * 120.0 + (hills - 0.5) * 16.0;

    // Mountains rise sharply where the continent noise is high.
    let m = (continent - 0.58).max(0.0);
    h += m * m * 2200.0;

    // Rivers: carve a channel where a second noise field is close to 0.5.
    let r = (fbm(x * 0.0045, z * 0.0045, SEED + 13, 3) - 0.5).abs();
    let river = (1.0 - r / 0.02).clamp(0.0, 1.0);
    let river = river * river * (3.0 - 2.0 * river);
    let k = river * (1.0 - ((h - 12.0) / 20.0).clamp(0.0, 1.0));
    h += (-2.2 - h) * k;

    h
}

/// Height of the *rendered mesh* at a world position: linear interpolation
/// over the same triangles that `chunk::build_chunk_mesh` emits (diagonal
/// from the +X corner to the +Z corner of each cell). Use this for collision.
pub fn ground_height(x: f32, z: f32) -> f32 {
    let gx = (x / CELL_SIZE).floor();
    let gz = (z / CELL_SIZE).floor();
    let fx = x / CELL_SIZE - gx;
    let fz = z / CELL_SIZE - gz;
    let x0 = gx * CELL_SIZE;
    let z0 = gz * CELL_SIZE;
    let h00 = height_at(x0, z0);
    let h10 = height_at(x0 + CELL_SIZE, z0);
    let h01 = height_at(x0, z0 + CELL_SIZE);
    let h11 = height_at(x0 + CELL_SIZE, z0 + CELL_SIZE);
    if fx + fz <= 1.0 {
        h00 + (h10 - h00) * fx + (h01 - h00) * fz
    } else {
        h11 + (h01 - h11) * (1.0 - fx) + (h10 - h11) * (1.0 - fz)
    }
}

/// Approximate steepness (rise over run) at a world position.
pub fn slope_at(x: f32, z: f32) -> f32 {
    let dx = height_at(x + 1.0, z) - height_at(x - 1.0, z);
    let dz = height_at(x, z + 1.0) - height_at(x, z - 1.0);
    (dx * dx + dz * dz).sqrt() * 0.5
}

/// 0..1 noise used to cluster trees into forests.
pub fn forest_density(x: f32, z: f32) -> f32 {
    fbm(x * 0.008, z * 0.008, SEED + 21, 3)
}

/// Ground colour (sRGB) from height, steepness and a little per-vertex noise.
pub fn surface_color(h: f32, slope: f32, x: f32, z: f32) -> [f32; 3] {
    const SAND: [f32; 3] = [0.78, 0.71, 0.50];
    const SEABED: [f32; 3] = [0.45, 0.42, 0.33];
    const GRASS: [f32; 3] = [0.27, 0.45, 0.18];
    const DARK_GRASS: [f32; 3] = [0.17, 0.35, 0.13];
    const ROCK: [f32; 3] = [0.46, 0.45, 0.44];
    const SNOW: [f32; 3] = [0.93, 0.95, 0.97];

    let variation = value_noise(x * 0.35, z * 0.35, SEED + 3);
    let mut c = lerp3(GRASS, DARK_GRASS, variation);
    c = lerp3(c, SAND, 1.0 - smooth(1.2, 3.0, h));
    c = lerp3(c, SEABED, smooth(-0.5, -4.0, h));
    let rock_t = smooth(0.30, 0.55, slope).max(smooth(38.0, 55.0, h));
    c = lerp3(c, ROCK, rock_t);
    let snow_t = smooth(62.0, 75.0, h) * (1.0 - smooth(0.5, 0.8, slope));
    lerp3(c, SNOW, snow_t)
}

/// Finds a walkable spot near the origin (gentle slope, a few metres above the sea).
pub fn find_spawn() -> (f32, f32) {
    for ring in 0..300 {
        let radius = ring as f32 * 12.0;
        let steps = (ring * 6).max(1);
        for s in 0..steps {
            let angle = TAU * s as f32 / steps as f32;
            let (x, z) = (radius * angle.cos(), radius * angle.sin());
            let h = ground_height(x, z);
            if h > 4.0 && h < 12.0 && slope_at(x, z) < 0.25 {
                return (x, z);
            }
        }
    }
    (0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic_and_in_range() {
        for i in -50..50 {
            let a = hash2(i, i * 3, SEED);
            assert_eq!(a, hash2(i, i * 3, SEED));
            assert!((0.0..1.0).contains(&a));
        }
    }

    #[test]
    fn ground_height_matches_height_at_on_grid() {
        for i in -20..20 {
            let x = i as f32 * CELL_SIZE;
            let z = (i * 7) as f32 * CELL_SIZE;
            assert!((ground_height(x, z) - height_at(x, z)).abs() < 1e-3);
        }
    }

    #[test]
    fn ground_height_is_continuous() {
        let mut prev = ground_height(-100.0, 37.0);
        let mut x = -100.0;
        while x < 100.0 {
            x += 0.05;
            let h = ground_height(x, 37.0);
            assert!((h - prev).abs() < 1.0, "jump at x={x}");
            prev = h;
        }
    }

    #[test]
    fn heights_are_bounded() {
        for i in -100..100 {
            let h = height_at(i as f32 * 53.0, i as f32 * -31.0);
            assert!(h > -80.0 && h < 250.0, "h={h}");
        }
    }

    #[test]
    fn spawn_is_on_land() {
        let (x, z) = find_spawn();
        assert!(ground_height(x, z) > 3.0);
    }
}

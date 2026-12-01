// Turns on the textured-terrain code path only when the texture file exists,
// so a missing asset can never leave the terrain waiting forever for an image.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_terrain_texture)");
    println!("cargo:rerun-if-changed=assets/textures/terrain_albedo.png");
    if std::path::Path::new("assets/textures/terrain_albedo.png").exists() {
        println!("cargo:rustc-cfg=has_terrain_texture");
    }
}

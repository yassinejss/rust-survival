# Asset licenses

This version contains **no third-party assets**. All geometry is generated in
code (terrain, trees, rocks, building pieces) and all UI is built from Bevy UI
nodes and the default font bundled with Bevy (see Bevy's own license, MIT/Apache-2.0).

No 3D models, textures, icons or sounds have been added yet. When assets are
added (e.g. CC0 packs from Kenney, Quaternius, Poly Haven, ambientCG), list each
one here with source URL, author and license.

## Android launcher icon (android/app/src/main/res/mipmap-*)
- Source: image supplied by the project owner (`1000052529.webp`, 480x480), resized
  into launcher densities (mdpi..xxxhdpi), an adaptive foreground (glyph on
  transparent) with solid background #CD412B, round variants and a monochrome layer.
- Caution: this image appears to be the logo of the game "Rust" (Facepunch Studios).
  It is a trademark of its owner and is NOT covered by this project's license.
  Fine for a private test build; replace it with your own artwork before any
  public release (Play Store, sharing the APK).

## assets/icons/item_0.png .. item_15.png
- Original artwork drawn by `scripts/make_icons.py` (Pillow) for this project;
  no third-party material. Same license as the project code (MIT).

## First-person arms, hands and tools
- Generated in code (`src/viewmodel.rs`) from primitive meshes; no external model files.

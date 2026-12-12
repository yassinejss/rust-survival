# Rust Survival (Milestone 1)

An original open-world survival game for Android and Linux desktop, written in Rust with the Bevy engine.
Inspired by the genre of PC survival games; it contains no code, art or sound from any commercial game.

## Build status

The Linux desktop build and tests are verified with the pinned `bevy = 0.16.1`.
Interactive graphics are not verified in headless Codespaces. Android builds and
device behavior are not revalidated by the Linux workflow; see `TERMUX_BUILD.md`
for the Android build loop.

## What Milestone 1 contains

- Procedural world: ocean, beaches, grassland, forests, hills, mountains with snow, rivers.
- Chunk streaming: 64 m chunks around the player; each chunk is ONE merged mesh
  (terrain + trees + rocks = one draw call). Chunks load nearest-first with a per-frame budget.
- Fog, a sun, a translucent water plane that follows the player. No MSAA, no shadows (mobile-friendly).
- First-person controller: walk, sprint, crouch, jump, gravity, slope limit, swimming at the surface, head bob.
  Collision uses the same height function the mesh is built from.
- Touch controls: floating left joystick, right-side swipe to look, JUMP / RUN / CROUCH buttons.
- Desktop controls: WASD, captured mouse look, left-click use, right-click building placement, Space, Shift, Ctrl/C, Escape.
- Debug overlay: fps, loaded chunks, position.
- Android project (GameActivity), build script, GitHub Actions workflow.
- Unit tests for terrain and chunk meshing (`cargo test`).

## What is NOT in Milestone 1

Day/night cycle, survival stats and HUD, resources, inventory, crafting, building, weapons, animals/AI,
sound, textures/PBR assets, settings screen, multiplayer, LOD, tree collision. These are Milestones 2-6.
Multiplayer is **not** implemented; only the code layout (world generation is a pure function of a seed, which
helps a future server-authoritative design).

## Controls

| Action | Android | Desktop |
|--------|---------|---------|
| Move | left-half joystick | WASD |
| Look | swipe on right half | mouse |
| Jump | JUMP button | Space |
| Sprint | hold RUN (and push forward) | Shift |
| Crouch | hold CROUCH | Ctrl or C |
| Use/interact | USE button | captured left click or E |
| Place building | PLACE button | captured right click or R |
| Pause/release pointer | pause button | Escape |

## Project layout

```
Cargo.toml            bevy pinned; cdylib for Android + normal bin for desktop
src/lib.rs            Android entry (#[bevy_main]); exports run()
src/main.rs           desktop entry
src/game.rs           app + window setup
src/settings.rs       graphics presets, sensitivity
src/world/terrain.rs  noise, height, biome colours, spawn search (std-only, unit tested)
src/world/chunk.rs    chunk mesh builder (terrain + props)
src/world/mod.rs      chunk streaming, water, fog
src/player/           input abstraction + first-person controller
src/ui/               debug HUD + touch controls
android/              Gradle project (GameActivity, manifest, icon)
scripts/              build_android.sh, build_linux.sh, check.sh
.github/workflows/    android.yml (remote APK build)
```

Future survival systems get their own modules next to these (`survival/`, `inventory/`, `crafting/`,
`building/`, `animals/`, `networking/`); empty placeholder modules were deliberately not created.

## Build

- Easiest (phone only): GitHub Actions, see `TERMUX_BUILD.md`.
- Linux desktop: install the dependencies in [`docs/LINUX_DESKTOP.md`](docs/LINUX_DESKTOP.md), then run `./scripts/build_linux.sh` and `./scripts/run_linux.sh`.
- Linux AppImage: `./scripts/package_appimage.sh`; output is `dist/RustSurvival.AppImage`.
- Android on a Linux PC: install Rust, JDK 17, Android SDK + NDK 26, `cargo install cargo-ndk --locked`,
  Gradle 8.7, set `ANDROID_HOME`, then `./scripts/build_android.sh`. Output: `dist/RustSurvival-debug.apk`.

## Known limitations / risks

- Chunk meshes are built on the main thread (2 per frame); expect small hitches when moving fast. Async generation is a planned improvement.
- No LOD yet; view distance is the main performance control.
- The APK is debug-signed (fine for sideloading, not for Google Play).
- `androidx.games:games-activity:2.0.2` must match the `android-activity` crate Bevy 0.16 uses. If the app
  crashes at startup with a GameActivity/JNI error, this pairing is the first suspect.
- Target devices: Android 9+ (minSdk 28), arm64, Vulkan or GLES 3.

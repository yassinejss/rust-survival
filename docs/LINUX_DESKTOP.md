# Linux desktop build

This is the native desktop build of the existing Rust Survival game. It uses
the same Bevy 0.16.1 app, world, player, inventory, survival systems, assets,
and text save format as Android.

## Dependencies

On Ubuntu/Debian, install the Rust stable toolchain and Bevy's native
development libraries:

```sh
sudo apt-get update
sudo apt-get install -y \
  build-essential \
  pkg-config \
  libasound2-dev \
  libudev-dev \
  libwayland-dev \
  libxkbcommon-dev \
  libvulkan1 \
  mesa-vulkan-drivers
```

`libvulkan1` and a host Vulkan driver are runtime requirements; do not bundle
GPU vendor drivers in the AppImage. A desktop session with a working X11 or
Wayland display is required to interactively run the game.

## Build, test and run

Run these commands from the repository root:

```sh
cargo fmt --check
cargo check --locked --all-targets
cargo test --locked
./scripts/build_linux.sh
./scripts/run_linux.sh
```

The optimized executable is `target/release/rust_survival`. The build script
only builds; the run script starts the game. The window opens at 1280×720 and
is resizable.

Linux enables Vulkan and desktop GL as available backends. Android keeps its
existing GLES-only renderer and disabled GPU preprocessing.

## Desktop controls

| Action | Control |
|---|---|
| Move | WASD |
| Look | Mouse after clicking the world to capture the pointer |
| Use/interact | Left click after capture, or E |
| Place selected building | Right click after capture, or R |
| Jump / sprint / crouch | Space / Shift / Ctrl or C |
| Inventory / map | Tab / M |
| Release pointer and pause | Escape |
| Resume | Escape |

The first click on the world captures the pointer only; it does not also
trigger the use action. Clicking UI controls does not capture it. Android
touch controls are unchanged.

## Save data and assets

On Linux, saves and settings are stored under `$XDG_DATA_HOME/rust-survival`,
or `$HOME/.local/share/rust-survival` when `XDG_DATA_HOME` is unset or not an
absolute path. When an XDG file does not exist, the game copies the matching
legacy `save.txt` or `settings.txt` from the process working directory. It
does not replace an XDG file or delete the legacy copy.

In development, assets load from `assets/` relative to the repository root.
The AppImage launcher sets `RUST_SURVIVAL_ASSET_ROOT` to its bundled assets
directory, so it can be started from any working directory.

## AppImage

Build `dist/RustSurvival.AppImage` with:

```sh
./scripts/package_appimage.sh
```

The packaging script builds the release executable, stages it with the
existing `assets/`, desktop entry and application icon, deploys required
shared libraries, and creates an x86_64 AppImage. It includes the Vulkan
loader when available, but not a Vulkan ICD or GPU vendor driver. AppImage
launch still requires a host display stack and compatible graphics driver.

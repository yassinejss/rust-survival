#!/usr/bin/env bash
# Desktop build for quick testing (Linux). Needs the system libraries Bevy uses:
#   Debian/Ubuntu: sudo apt install build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo run --release

#!/usr/bin/env bash
# Build the optimized Linux desktop executable. On Debian/Ubuntu:
#   sudo apt install build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo build --locked --release --bin rust_survival
echo "Built: $ROOT/target/release/rust_survival"

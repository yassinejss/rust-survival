#!/usr/bin/env bash
# Formatting, compile check and unit tests (desktop target).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo fmt --check
cargo check --all-targets
cargo test
echo "All checks passed."

#!/usr/bin/env bash
# Build and launch Ro-Gallery (needs ro-theme installed, or QML_IMPORT_PATH set to its qml folder).
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --locked --jobs "${CARGO_BUILD_JOBS:-2}"
exec ./target/release/ro-gallery "$@"

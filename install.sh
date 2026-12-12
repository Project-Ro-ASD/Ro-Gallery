#!/usr/bin/env bash
# Install Ro-Gallery for the current user (ro-theme, kf6-kirigami and
# kf6-qqc2-desktop-style must be installed system-wide).
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --locked --jobs "${CARGO_BUILD_JOBS:-2}"
install -Dpm0755 target/release/ro-gallery "$HOME/.local/bin/ro-gallery"
install -Dpm0644 ro-gallery.desktop "$HOME/.local/share/applications/ro-gallery.desktop"
install -Dpm0644 assets/ro-gallery.svg "$HOME/.local/share/icons/hicolor/scalable/apps/ro-gallery.svg"
install -Dpm0644 data/org.roasd.RoGallery.metainfo.xml "$HOME/.local/share/metainfo/org.roasd.RoGallery.metainfo.xml"
update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
echo "Ro-Gallery kuruldu: $HOME/.local/bin/ro-gallery"

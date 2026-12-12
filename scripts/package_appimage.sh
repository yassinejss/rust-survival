#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

command -v curl >/dev/null || {
    echo "ERROR: curl is required to download linuxdeploy and appimagetool." >&2
    exit 1
}
command -v ldconfig >/dev/null || {
    echo "ERROR: ldconfig is required to locate the Vulkan loader." >&2
    exit 1
}

./scripts/build_linux.sh

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/rust-survival-appimage.XXXXXX")"
trap 'rm -rf -- "$WORK_DIR"' EXIT

LINUXDEPLOY="$WORK_DIR/linuxdeploy-x86_64.AppImage"
APPIMAGETOOL="$WORK_DIR/appimagetool-x86_64.AppImage"
curl --fail --location --retry 3 \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage \
    --output "$LINUXDEPLOY"
curl --fail --location --retry 3 \
    https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage \
    --output "$APPIMAGETOOL"
chmod +x "$LINUXDEPLOY" "$APPIMAGETOOL"

APPDIR="$WORK_DIR/AppDir"
mkdir -p \
    "$APPDIR/usr/bin" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor/512x512/apps" \
    "$APPDIR/usr/share/rust-survival"
install -m 755 target/release/rust_survival "$APPDIR/usr/bin/rust_survival"
cp -a assets "$APPDIR/usr/share/rust-survival/assets"
install -m 644 packaging/linux/rust-survival.desktop \
    "$APPDIR/usr/share/applications/rust-survival.desktop"
install -m 644 android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png \
    "$APPDIR/usr/share/icons/hicolor/512x512/apps/rust-survival.png"
install -m 755 packaging/linux/AppRun "$APPDIR/AppRun"
ln -s usr/share/icons/hicolor/512x512/apps/rust-survival.png "$APPDIR/.DirIcon"

VULKAN_LOADER="$(ldconfig -p | awk '$1 == "libvulkan.so.1" { print $NF; exit }')"
DEPLOY_ARGS=(
    --appdir "$APPDIR"
    --executable "$APPDIR/usr/bin/rust_survival"
    --desktop-file "$APPDIR/usr/share/applications/rust-survival.desktop"
    --icon-file "$APPDIR/usr/share/icons/hicolor/512x512/apps/rust-survival.png"
)
if [ -n "$VULKAN_LOADER" ]; then
    DEPLOY_ARGS+=(--library "$VULKAN_LOADER")
fi

APPIMAGE_EXTRACT_AND_RUN=1 "$LINUXDEPLOY" "${DEPLOY_ARGS[@]}"

mkdir -p "$ROOT/dist"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" \
    "$APPDIR" "$WORK_DIR/RustSurvival.AppImage"
install -m 755 "$WORK_DIR/RustSurvival.AppImage" "$ROOT/dist/RustSurvival.AppImage"

file "$ROOT/dist/RustSurvival.AppImage"
du -h "$ROOT/dist/RustSurvival.AppImage"

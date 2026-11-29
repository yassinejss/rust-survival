#!/usr/bin/env bash
# Builds the Rust library for arm64-v8a, packs it into the Android project and
# produces dist/RustSurvival-debug.apk (debug-signed, installable).
# Needs a Linux/macOS machine with Rust, JDK 17, Android SDK + NDK, cargo-ndk, Gradle.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

LIB_NAME="librust_survival.so"
JNI_DIR="android/app/src/main/jniLibs/arm64-v8a"
APK_SRC="android/app/build/outputs/apk/debug/app-debug.apk"
APK_OUT="dist/RustSurvival-debug.apk"

fail() { echo "ERROR: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "'$1' not found. $2"; }

echo "==> 1/7 Checking dependencies"
need cargo "Install Rust: https://rustup.rs"
need rustup "Install Rust via rustup: https://rustup.rs"
need java "Install JDK 17."
need cargo-ndk "Run: cargo install cargo-ndk --locked"
if command -v gradle >/dev/null 2>&1; then
  GRADLE="gradle"
elif [ -x android/gradlew ]; then
  GRADLE="android/gradlew"
else
  fail "Gradle not found (need 'gradle' 8.7+ on PATH, or android/gradlew)."
fi

echo "==> 2/7 Checking Android SDK and NDK"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
[ -n "$SDK" ] && [ -d "$SDK" ] || fail "Set ANDROID_HOME to your Android SDK directory."
export ANDROID_HOME="$SDK"
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
  if [ -d "$SDK/ndk" ]; then
    ANDROID_NDK_HOME="$(ls -d "$SDK"/ndk/*/ 2>/dev/null | sort -V | tail -n 1 || true)"
    ANDROID_NDK_HOME="${ANDROID_NDK_HOME%/}"
  fi
fi
[ -n "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_NDK_HOME" ] || fail "NDK not found. Install one with: sdkmanager \"ndk;26.3.11579264\""
export ANDROID_NDK_HOME
echo "    SDK: $ANDROID_HOME"
echo "    NDK: $ANDROID_NDK_HOME"

echo "==> 3/7 Checking Rust target"
if ! rustup target list --installed | grep -q '^aarch64-linux-android$'; then
  echo "    Installing aarch64-linux-android target"
  rustup target add aarch64-linux-android
fi

echo "==> 4/7 Compiling Rust for arm64-v8a (release)"
# Android 15+ devices may use 16 KB memory pages.
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
mkdir -p "$JNI_DIR"
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --lib

echo "==> 5/7 Copying native libraries"
[ -f "$JNI_DIR/$LIB_NAME" ] || fail "$JNI_DIR/$LIB_NAME was not produced."
if [ ! -f "$JNI_DIR/libc++_shared.so" ]; then
  CXX_SO="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"
  if [ -f "$CXX_SO" ]; then
    cp "$CXX_SO" "$JNI_DIR/"
  else
    echo "    WARNING: libc++_shared.so not found; the app may crash on start."
  fi
fi
ls -l "$JNI_DIR"

echo "==> 6/7 Building the APK with Gradle"
( cd android && rm -f "app/build/outputs/apk/debug/app-debug.apk" )
if [ "$GRADLE" = "android/gradlew" ]; then
  ( cd android && ./gradlew --no-daemon assembleDebug )
else
  ( cd android && gradle --no-daemon assembleDebug )
fi

echo "==> 7/7 Copying the APK to dist/"
[ -f "$APK_SRC" ] || fail "Gradle finished but $APK_SRC does not exist."
mkdir -p dist
cp "$APK_SRC" "$APK_OUT"
[ -s "$APK_OUT" ] || fail "$APK_OUT is missing or empty."
echo "APK ready: $ROOT/$APK_OUT ($(du -h "$APK_OUT" | cut -f1))"

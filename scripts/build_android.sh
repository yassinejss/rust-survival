#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

LIB_NAME="librust_survival.so"
ABI="armeabi-v7a"
TARGET="armv7-linux-androideabi"
JNI_DIR="android/app/src/main/jniLibs/$ABI"
APK_SRC="android/app/build/outputs/apk/debug/app-debug.apk"
APK_OUT="dist/RustSurvival-debug.apk"

fail() { echo "ERROR: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "'$1' not found. $2"; }

echo "==> 1/7 Checking dependencies"
need cargo "Install Rust."
need rustup "Install Rust via rustup."
need java "Install JDK 17."
need cargo-ndk "Run: cargo install cargo-ndk --locked"

if command -v gradle >/dev/null 2>&1; then
  GRADLE="gradle"
elif [ -x android/gradlew ]; then
  GRADLE="android/gradlew"
else
  fail "Gradle not found."
fi

echo "==> 2/7 Checking Android SDK and NDK"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
[ -n "$SDK" ] && [ -d "$SDK" ] || fail "Set ANDROID_HOME."

export ANDROID_HOME="$SDK"

if [ -z "${ANDROID_NDK_HOME:-}" ]; then
  ANDROID_NDK_HOME="$(ls -d "$SDK"/ndk/*/ 2>/dev/null | sort -V | tail -n 1 || true)"
  ANDROID_NDK_HOME="${ANDROID_NDK_HOME%/}"
fi

[ -n "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_NDK_HOME" ] || fail "NDK not found."
export ANDROID_NDK_HOME

echo "SDK: $ANDROID_HOME"
echo "NDK: $ANDROID_NDK_HOME"

echo "==> 3/7 Checking Rust target"
if ! rustup target list --installed | grep -q "^$TARGET$"; then
  rustup target add "$TARGET"
fi

echo "==> 4/7 Compiling Rust for ARMv7 32-bit"
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"

rm -rf android/app/src/main/jniLibs
mkdir -p "$JNI_DIR"

cargo ndk -t "$ABI" -o android/app/src/main/jniLibs build --release --lib

echo "==> 5/7 Copying native libraries"
[ -f "$JNI_DIR/$LIB_NAME" ] || fail "$JNI_DIR/$LIB_NAME was not produced."

CXX_SO="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/arm-linux-androideabi/libc++_shared.so"

if [ -f "$CXX_SO" ]; then
  cp "$CXX_SO" "$JNI_DIR/"
else
  echo "WARNING: libc++_shared.so not found."
fi

ls -lh "$JNI_DIR"

echo "==> 6/7 Building APK with Gradle"
rm -f "$APK_SRC"

if [ "$GRADLE" = "android/gradlew" ]; then
  (cd android && ./gradlew --no-daemon assembleDebug)
else
  (cd android && gradle --no-daemon assembleDebug)
fi

echo "==> 7/7 Copying APK"
[ -f "$APK_SRC" ] || fail "APK not found."

mkdir -p dist
cp "$APK_SRC" "$APK_OUT"

[ -s "$APK_OUT" ] || fail "APK is empty."

echo "APK ready: $ROOT/$APK_OUT"
du -h "$APK_OUT"

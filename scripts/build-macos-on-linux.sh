#!/usr/bin/env bash
# Builds the macOS app (Apple Silicon) on Linux: Tauri compiles it with clang, lld and
# the macOS SDK. Tauri bundles .app and .dmg only on macOS, so that part is done here.
# Needs clang, lld, xorriso and the Rust target aarch64-apple-darwin.
set -euo pipefail
cd "$(dirname "$0")/.."

SDK_VERSION=26.1
SDK_CACHE="$HOME/.cache/macos-sdk"
TARGET=aarch64-apple-darwin

export SDKROOT="$SDK_CACHE/MacOSX$SDK_VERSION.sdk"
if [ ! -d "$SDKROOT" ]; then
  mkdir -p "$SDK_CACHE/partial"
  curl -fsSL "https://github.com/joseluisq/macosx-sdks/releases/download/$SDK_VERSION/MacOSX$SDK_VERSION.sdk.tar.xz" |
    tar -xJ -C "$SDK_CACHE/partial"
  mv "$SDK_CACHE/partial/MacOSX$SDK_VERSION.sdk" "$SDKROOT"
fi

export MACOSX_DEPLOYMENT_TARGET=11.0
export CC_aarch64_apple_darwin=clang
export CXX_aarch64_apple_darwin=clang++
export AR_aarch64_apple_darwin=llvm-ar
export CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=clang
export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-Clink-arg=--target=arm64-apple-macos$MACOSX_DEPLOYMENT_TARGET -Clink-arg=-fuse-ld=lld"
pnpm tauri build --no-bundle --target "$TARGET"

node scripts/bundle-macos.mjs "src-tauri/target/$TARGET/release"

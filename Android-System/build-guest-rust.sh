#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to an installed Android NDK}"
toolchain="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
linker="$toolchain/x86_64-linux-android29-clang"
test -x "$linker" || { echo "Android NDK linker not found" >&2; exit 1; }
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$linker"
cargo build --manifest-path "$root/guest-rust/Cargo.toml" --target x86_64-linux-android --release
dest="$root/device/windowbridge/desktop/home/jni/x86_64"
mkdir -p "$dest"
cp "$root/guest-rust/target/x86_64-linux-android/release/libwindowbridge_guest.so" "$dest/"

#!/usr/bin/env bash
# Run on a Linux build machine with Repo, Rust and Android NDK installed.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
workspace=${1:?Usage: build-cloud.sh /absolute/path/to/aosp}
[[ "$workspace" = /* ]] || { echo "Use an absolute workspace path" >&2; exit 1; }
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to the Linux Android NDK directory}"
for tool in repo cargo rustup git python3; do
  command -v "$tool" >/dev/null || { echo "Missing: $tool" >&2; exit 1; }
done
test -x "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android29-clang" || {
  echo "Android NDK Linux toolchain not found" >&2
  exit 1
}
mkdir -p "$workspace"
available=$(df -Pk "$workspace" | awk 'NR==2 {print $4}')
if (( available < 400 * 1024 * 1024 )); then
  echo "AOSP requires about 400 GB free for checkout and build. Choose a larger volume." >&2
  exit 1
fi
cd "$workspace"
if [[ ! -d .repo ]]; then
  repo init --partial-clone -u https://android.googlesource.com/platform/manifest -b android17-release
fi
repo sync -c -j"${WB_SYNC_JOBS:-8}"
rustup target add x86_64-linux-android
"$root/build-guest-rust.sh"
"$root/build-image.sh" "$workspace"

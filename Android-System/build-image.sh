#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
aosp=$(cd "${1:?Pass the path to an AOSP checkout}" && pwd)
test -f "$aosp/build/envsetup.sh" || { echo "AOSP checkout not found" >&2; exit 1; }
test -f "$root/device/windowbridge/desktop/home/jni/x86_64/libwindowbridge_guest.so" || {
  echo "Build the guest Rust library first with build-guest-rust.sh" >&2
  exit 1
}
dest="$aosp/device/windowbridge/desktop"
if test -e "$dest"; then
  if ! diff -qr "$root/device/windowbridge/desktop" "$dest" >/dev/null; then
    echo "Overlay differs at $dest. Review it before replacing it." >&2
    exit 1
  fi
else
  mkdir -p "$(dirname "$dest")"
  cp -a "$root/device/windowbridge/desktop" "$dest"
fi
cd "$aosp"
set +u
source build/envsetup.sh
lunch "${WB_LUNCH_TARGET:-windowbridge_x86_64-aosp_current-userdebug}"
set -u
if test -n "${WB_BUILD_JOBS:-}"; then
  m "-j${WB_BUILD_JOBS}"
else
  m
fi
echo "Build output: ${ANDROID_PRODUCT_OUT:-$aosp/out/target/product/generic_x86_64}"
echo "Boot requires matching emulator kernel and vendor images."

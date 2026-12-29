#!/bin/sh
# Usage (Linux, with the Windows Rust target, mingw-w64 and nsis): UPDATE_REPO=user/repo ./release.sh
# Before a new release raise the version in Cargo.toml.
set -e
x86_64-w64-mingw32-windres win/app.rc -O coff -o /tmp/res.o
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc RUSTFLAGS="-C link-arg=/tmp/res.o -C strip=symbols"
cargo build --release --target x86_64-pc-windows-gnu
mkdir -p dist
makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)" -DBIN=../target/x86_64-pc-windows-gnu/release -DOUT="$PWD/dist/Android-Desktop-Setup.exe" installer/setup.nsi
V=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
printf '%s\n%s\n' "$V" "$(sha256sum dist/Android-Desktop-Setup.exe | cut -d' ' -f1)" > dist/version.txt

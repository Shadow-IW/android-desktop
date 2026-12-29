#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --bin windowbridge-runtime --quiet
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/sdk"/{emulator,platform-tools,build-tools/34.0.0}
printf '#!/bin/sh\nif [ "$1" = "-avd" ]; then exit 0; fi\nexit 0\n' > "$tmp/sdk/emulator/emulator"
# Keep the fake emulator alive during a launch.
cat > "$tmp/sdk/emulator/emulator" <<'SH'
#!/bin/sh
echo "$*" >> "$EMULATOR_LOG"
case " $* " in *" -no-window "*) exec sleep 60;; *) exit 0;; esac
SH
cat > "$tmp/sdk/platform-tools/adb" <<'SH'
#!/bin/sh
case " $* " in *" getprop "*) echo 1;; *" input tap "*|*" input motionevent "*) echo "$*" >> "$TAP_LOG";; *) echo Success;; esac
SH
cat > "$tmp/sdk/build-tools/34.0.0/aapt" <<'SH'
#!/bin/sh
echo "package: name='org.example.demo' versionCode='1'"
SH
cat > "$tmp/scrcpy" <<'SH'
#!/bin/sh
echo "$*" >> "$SCRCPY_LOG"
sleep 2
exit 0
SH
chmod +x "$tmp/sdk/emulator/emulator" "$tmp/sdk/platform-tools/adb" "$tmp/sdk/build-tools/34.0.0/aapt" "$tmp/scrcpy"
export ANDROID_HOME="$tmp/sdk" WINDOWBRIDGE_AVD=Test WINDOWBRIDGE_SCRCPY="$tmp/scrcpy"
export LOCALAPPDATA="$tmp/local" EMULATOR_LOG="$tmp/emulator-log" SCRCPY_LOG="$tmp/scrcpy-log"
target/debug/windowbridge-runtime full
target/debug/windowbridge-runtime launch --apk "$tmp/demo.apk" --host-window 1 &
first=$!
target/debug/windowbridge-runtime launch --apk "$tmp/demo.apk" --host-window 2 &
second=$!
wait "$first"
wait "$second"
test "$(grep -c -- '-no-window' "$EMULATOR_LOG")" -eq 1
test "$(grep -c -- '--new-display' "$SCRCPY_LOG")" -eq 2
export TAP_LOG="$tmp/taps"
printf '120 480\ninvalid\n' | target/debug/windowbridge-runtime launch --apk "$tmp/demo.apk" --host-window 1 --game-mode --input-pipe
grep -q 'input tap 120 480' "$TAP_LOG"
printf 'down 120 480\nup 120 480\n' | target/debug/windowbridge-runtime launch --apk "$tmp/demo.apk" --host-window 1 --game-mode --input-pipe
grep -q 'input motionevent DOWN 120 480' "$TAP_LOG"
grep -q 'input motionevent UP 120 480' "$TAP_LOG"
# Let the shared broker release its emulator before deleting the test directory.
sleep 6
echo 'Mock shared runtime and input smoke test passed' 

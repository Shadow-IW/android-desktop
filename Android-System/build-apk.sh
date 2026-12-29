#!/usr/bin/env bash
# Build the lightweight home application with installed Android SDK tools.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
: "${ANDROID_JAR:?Path to android.jar required}"
: "${ANDROID_BUILD_TOOLS:?Path to Android build-tools directory required}"
: "${JAVA_HOME:?JDK directory required}"
: "${WINDOWBRIDGE_KEYSTORE:?Path to an existing signing keystore required}"
: "${WINDOWBRIDGE_KEY_ALIAS:?Signing key alias required}"
out="${1:?Output APK path required}"
home="$root/device/windowbridge/desktop/home"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/gen" "$tmp/classes" "$tmp/dex"
"$ANDROID_BUILD_TOOLS/aapt2" compile --dir "$home/res" -o "$tmp/resources.zip"
"$ANDROID_BUILD_TOOLS/aapt2" link -I "$ANDROID_JAR" --manifest "$home/AndroidManifest.xml" \
  --java "$tmp/gen" --min-sdk-version 29 --target-sdk-version 35 \
  -o "$tmp/resources.apk" "$tmp/resources.zip"
mapfile -t sources < <(find "$home/src" "$tmp/gen" -name '*.java')
"$JAVA_HOME/bin/javac" -source 8 -target 8 -classpath "$ANDROID_JAR" -d "$tmp/classes" "${sources[@]}"
mapfile -t classes < <(find "$tmp/classes" -name '*.class')
"$JAVA_HOME/bin/java" -cp "$ANDROID_BUILD_TOOLS/lib/d8.jar" com.android.tools.r8.D8 \
  --lib "$ANDROID_JAR" --min-api 29 --output "$tmp/dex" "${classes[@]}"
python3 - "$tmp/resources.apk" "$tmp/dex/classes.dex" <<'PY'
import sys,zipfile
with zipfile.ZipFile(sys.argv[1], 'a') as z:z.write(sys.argv[2], 'classes.dex', compress_type=zipfile.ZIP_STORED)
PY
"$ANDROID_BUILD_TOOLS/zipalign" -f 4 "$tmp/resources.apk" "$tmp/aligned.apk"
"$JAVA_HOME/bin/java" -jar "$ANDROID_BUILD_TOOLS/lib/apksigner.jar" sign \
  --ks "$WINDOWBRIDGE_KEYSTORE" --ks-key-alias "$WINDOWBRIDGE_KEY_ALIAS" --out "$out" "$tmp/aligned.apk"

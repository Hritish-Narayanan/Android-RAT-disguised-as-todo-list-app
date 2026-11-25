#!/usr/bin/env bash
# TodoApp APK build: aapt2 link -> d8 -> zip (with libsync.so) -> zipalign -> apksigner
# No Gradle, no AGP — raw SDK toolchain, so the whole thing is transparent and minimal.
set -euo pipefail

export JAVA_HOME="/Library/Java/JavaVirtualMachines/jdk-17.0.3.jdk/Contents/Home"
export PATH="$JAVA_HOME/bin:$PATH"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SDK="${ANDROID_SDK:-/opt/homebrew/share/android-commandlinetools}"
BT=$(find "$SDK/build-tools" -maxdepth 1 -mindepth 1 -type d | sort -V | tail -1)
AAPT2="$BT/aapt2"
D8="$BT/d8"
ZIPALIGN="$BT/zipalign"
APKSIGNER="$BT/apksigner"
PLATFORM="$SDK/platforms/android-34/android.jar"

MIN_SDK=26
TARGET_SDK=34
PKG="com.todo.app"

BUILD="$ROOT/build"
rm -rf "$BUILD"
mkdir -p "$BUILD/res" "$BUILD/classes" "$BUILD/obj" "$BUILD/gen"

echo "==> toolchain: $BT"
echo "==> platform:  $PLATFORM"

# --- 0. keystore (idempotent) -----------------------------------------------
KS="$ROOT/release.keystore"
if [ ! -f "$KS" ]; then
  echo "==> creating keystore (release/alias=release, pw=android, 10y)"
  keytool -genkeypair -v \
    -keystore "$KS" -alias release \
    -keyalg RSA -keysize 2048 -validity 3650 \
    -storepass android -keypass android \
    -dname "CN=To-Do, OU=Mobile, O=To-Do, L=Local, ST=Local, C=US"
fi

# --- 1. aapt2 compile resources ---------------------------------------------
echo "==> aapt2 compile"
"$AAPT2" compile --dir "$ROOT/android/res" -o "$BUILD/res.zip"

# --- 2. aapt2 link ----------------------------------------------------------
echo "==> aapt2 link"
"$AAPT2" link \
  -o "$BUILD/base.apk" \
  --manifest "$ROOT/android/manifest/AndroidManifest.xml" \
  -I "$PLATFORM" \
  --min-sdk-version "$MIN_SDK" \
  --target-sdk-version "$TARGET_SDK" \
  --java "$BUILD/gen" \
  "$BUILD/res.zip"

# --- 3. javac -> d8 ---------------------------------------------------------
echo "==> compile java (javac + d8)"
JAVASRC=$(find "$ROOT/android/src" -name '*.java' | tr '\n' ' ')
javac -source 8 -target 8 -bootclasspath "$PLATFORM" -cp "$PLATFORM" \
  -d "$BUILD/obj" $JAVASRC
"$D8" --min-api "$MIN_SDK" --output "$BUILD/classes" $(find "$BUILD/obj" -name '*.class')

# --- 4. assemble APK: base + dex + libsync.so -------------------------------
echo "==> assemble"
SO="$ROOT/core/target/aarch64-linux-android/release/libsync.so"
# base.apk already has resources. Add classes.dex + lib/arm64-v8a/libsync.so.
cd "$BUILD"
cp base.apk app.apk
# classes.dex goes at root of the zip
cd "$BUILD/classes"; zip -u "$BUILD/app.apk" classes.dex >/dev/null; cd "$BUILD"
# native lib under lib/arm64-v8a/
mkdir -p "$BUILD/stage/lib/arm64-v8a"
cp "$SO" "$BUILD/stage/lib/arm64-v8a/libsync.so"
cd "$BUILD/stage" && zip -r "$BUILD/app.apk" lib >/dev/null; cd "$BUILD"

# --- 5. zipalign ------------------------------------------------------------
echo "==> zipalign"
"$ZIPALIGN" -f 4 app.apk app-aligned.apk

# --- 6. apksigner -----------------------------------------------------------
echo "==> apksigner"
"$APKSIGNER" sign \
  --ks "$KS" --ks-key-alias release \
  --ks-pass pass:android --key-pass pass:android \
  --out "$ROOT/TodoApp.apk" \
  app-aligned.apk

# --- 7. verify --------------------------------------------------------------
echo "==> verify"
"$APKSIGNER" verify --print-certs "$ROOT/TodoApp.apk" | head -5
echo "==> aapt2 badging"
"$AAPT2" dump badging "$ROOT/TodoApp.apk" | grep -E "^package:|launchable-activity|sdkVersion|targetSdk" || true
echo
echo "BUILD OK: $ROOT/TodoApp.apk"
ls -la "$ROOT/TodoApp.apk"

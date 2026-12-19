#!/bin/bash
# Build SlimeWar for Android (64-bit ARM phones) without Gradle or Android
# Studio: cargo builds the game as a native library with the NDK, then the
# SDK's build-tools pack it into an APK and sign it.
#   android/build.sh            -> build/SlimeWar.apk
#   android/build.sh install    -> also install it on the phone (adb)
# Needs: rustup target aarch64-linux-android, and in $ANDROID_HOME
# (default ~/Android/Sdk) platform-tools, build-tools, platforms;android-36
# and an NDK. The signing key and its password (a .pass file next to it) are
# made once in ~/.secrets/personal/.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
CARGO=${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}
MIN_SDK=26

latest() { ls -d "$1"/*/ 2>/dev/null | sort -V | tail -1 | sed 's:/$::'; }
NDK=${ANDROID_NDK_HOME:-$(latest "$SDK/ndk")}
TOOLS=$(latest "$SDK/build-tools")
PLATFORM=$(latest "$SDK/platforms")
for need in "$NDK" "$TOOLS" "$PLATFORM"; do
    [ -d "$need" ] || { echo "Android SDK parts missing in $SDK: see README.md"; exit 1; }
done
LLVM=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin

# 1. the game as libslimewar_android.so
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$LLVM/aarch64-linux-android$MIN_SDK-clang
export CC_aarch64_linux_android=$LLVM/aarch64-linux-android$MIN_SDK-clang
export AR_aarch64_linux_android=$LLVM/llvm-ar
# 16 KB pages: required by newer phones (Android 15+)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
"$CARGO" build --release -p slimewar-android --target aarch64-linux-android
SO=target/aarch64-linux-android/release/libslimewar_android.so

# 2. the APK: manifest and icons, then the library (stored, page-aligned)
OUT=build/android
rm -rf "$OUT" && mkdir -p "$OUT/lib/arm64-v8a"
"$TOOLS/aapt2" compile --dir android/res -o "$OUT/res.zip"
"$TOOLS/aapt2" link -o "$OUT/base.apk" -I "$PLATFORM/android.jar" \
    --manifest android/AndroidManifest.xml "$OUT/res.zip"
cp "$SO" "$OUT/lib/arm64-v8a/"
(cd "$OUT" && zip -q -0 -r base.apk lib)
"$TOOLS/zipalign" -f -P 16 4 "$OUT/base.apk" "$OUT/aligned.apk"

# 3. sign it: Android installs only signed apps, and installs an update over
# the old app (keeping its settings) only if it has the same signature
# The key and its password live outside the project (never in git): the
# password in a file next to the key.
KS=${SLIMEWAR_KEYSTORE:-$HOME/.secrets/personal/slimewar-android.keystore}
PASS=${SLIMEWAR_KEYSTORE_PASS:-${KS%.keystore}.pass}
if [ ! -f "$KS" ]; then
    mkdir -p "$(dirname "$KS")" && chmod 700 "$(dirname "$KS")"
    (umask 077 && openssl rand -base64 24 | tr -d '\n' >"$PASS")
    keytool -genkeypair -keystore "$KS" -storepass:file "$PASS" -alias slimewar \
        -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=SlimeWar" >/dev/null
    chmod 600 "$KS"
fi
"$TOOLS/apksigner" sign --ks "$KS" --ks-pass "file:$PASS" --out build/SlimeWar.apk "$OUT/aligned.apk"
rm -rf "$OUT"
echo "built build/SlimeWar.apk ($(du -h build/SlimeWar.apk | cut -f1))"

if [ "${1:-}" = install ]; then
    "$SDK/platform-tools/adb" install -r build/SlimeWar.apk
    "$SDK/platform-tools/adb" shell am start -n com.slimewar.game/android.app.NativeActivity
fi

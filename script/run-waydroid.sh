#!/usr/bin/env bash
# Build the Android native library + APK, install it into Waydroid, and launch it.
#
#   script/run-waydroid.sh
#
# Env: APP_VERSION (Gradle versionName), APP_ID, ANDROID_HOME, ANDROID_NDK_HOME,
#      ANDROID_ABI (default: whatever the running Waydroid supports)
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
app_id="${APP_ID:-com.nicomua.guessgame}"

command -v waydroid >/dev/null || {
  echo "error: waydroid not found in PATH" >&2
  exit 1
}
status="$(waydroid status 2>/dev/null || true)"
if ! grep -q "Session:.*RUNNING" <<<"$status"; then
  echo "error: Waydroid session is not running (start it with 'waydroid session start')" >&2
  exit 1
fi

# cargo-ndk needs an SDK/NDK location; local.properties records it for Gradle.
if [ -z "${ANDROID_HOME:-}" ] && [ -f "$repo_root/android/local.properties" ]; then
  ANDROID_HOME="$(sed -n 's/^sdk\.dir=//p' "$repo_root/android/local.properties" | head -n1)"
  export ANDROID_HOME
fi
if [ -z "${ANDROID_NDK_HOME:-}" ] && [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME/ndk" ]; then
  ANDROID_NDK_HOME="$(find "$ANDROID_HOME/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n1)"
  export ANDROID_NDK_HOME
fi

# Waydroid's image decides the ABI: x86_64 images reject arm64-only APKs.
abi="${ANDROID_ABI:-}"
if [ -z "$abi" ]; then
  abilist="$(waydroid prop get ro.product.cpu.abilist 2>/dev/null || true)"
  case ",$abilist," in
    *,x86_64,*) abi=x86_64 ;;
    *,arm64-v8a,*) abi=arm64-v8a ;;
  esac
fi
if [ -z "$abi" ]; then
  case "$(uname -m)" in
    x86_64) abi=x86_64 ;;
    aarch64 | arm64) abi=arm64-v8a ;;
    *)
      echo "error: cannot pick an Android ABI for $(uname -m); set ANDROID_ABI" >&2
      exit 1
      ;;
  esac
fi
case "$abi" in
  arm64-v8a) rust_target=aarch64-linux-android ;;
  x86_64) rust_target=x86_64-linux-android ;;
  *) rust_target="${abi}-linux-android" ;;
esac
if command -v rustup >/dev/null; then
  rustup target add "$rust_target" >/dev/null
fi

echo "==> building native library ($abi)"
(
  cd "$repo_root/mobile-rust"
  RUST_FONTCONFIG_DLOPEN=on cargo ndk -t "$abi" \
    -o ../android/app/src/main/jniLibs --platform 26 build --lib --release
)

echo "==> assembling APK ($abi)"
(
  cd "$repo_root/android"
  ./gradlew --no-daemon -Pabi="$abi" :app:assembleRelease
)

apk="$repo_root/android/app/build/outputs/apk/release/app-release.apk"

echo "==> installing $apk"
waydroid app install "$apk"

# 'waydroid app install' exits 0 even when the platform service rejects the APK,
# so verify the package registered before launching it.
apps="$(waydroid app list 2>/dev/null || true)"
if ! grep -qF "packageName: $app_id" <<<"$apps"; then
  echo "error: $app_id was not registered after install" >&2
  echo "APK ABIs: $(unzip -Z1 "$apk" 2>/dev/null | sed -n 's#^lib/\([^/]*\)/.*#\1#p' | sort -u | tr '\n' ' ')" >&2
  echo "Waydroid: $(waydroid prop get ro.product.cpu.abilist 2>/dev/null || echo unknown)" >&2
  exit 1
fi

echo "==> launching $app_id"
waydroid app launch "$app_id"
echo "   (Waydroid returns here even if the app crashes; check the window)"

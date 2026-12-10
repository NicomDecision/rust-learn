#!/usr/bin/env bash
# Build the Android app, boot an emulator, install the APK, and launch it.
#
#   script/run-android-emulator.sh [--debug|--release] [--avd NAME] [--no-build] [--logs] [AVD]
#
# With no --avd (or EMULATOR_AVD / positional AVD) the first available AVD is
# used. An already-running emulator is reused. The build defaults to release;
# --debug builds a debug APK, --no-build reinstalls the existing APK, and
# --logs streams logcat for the app after launch.
#
# Env: APP_ID (default com.nicomua.guessgame), APP_VERSION, EMULATOR_AVD,
#      ANDROID_SERIAL (reuse a specific device/emulator), ANDROID_ABI,
#      ANDROID_HOME, ANDROID_NDK_HOME.
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
app_id="${APP_ID:-com.nicomua.guessgame}"
variant=release
no_build=0
logs=0
avd="${EMULATOR_AVD:-}"
serial="${ANDROID_SERIAL:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --debug) variant=debug ;;
    --release) variant=release ;;
    --no-build) no_build=1 ;;
    --logs) logs=1 ;;
    --avd)
      avd="${2:?--avd needs a value}"
      shift
      ;;
    -h | --help)
      sed -n '2,13p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    -*) echo "error: unknown option $1" >&2; exit 1 ;;
    *) avd="$1" ;;
  esac
  shift
done

# --- locate the SDK, NDK and tools -----------------------------------------
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [ -z "$sdk" ] && [ -f "$repo_root/android/local.properties" ]; then
  sdk="$(sed -n 's/^sdk\.dir=//p' "$repo_root/android/local.properties" | head -n1)"
fi
if [ -z "$sdk" ]; then
  for d in "$HOME/Library/Android/sdk" "$HOME/Android/Sdk" "$HOME/Android/sdk"; do
    [ -d "$d" ] && sdk="$d" && break
  done
fi
[ -n "$sdk" ] && [ -d "$sdk" ] || {
  echo "error: Android SDK not found; set ANDROID_HOME" >&2
  exit 1
}
export ANDROID_HOME="$sdk"

if [ -z "${ANDROID_NDK_HOME:-}" ] && [ -d "$sdk/ndk" ]; then
  ANDROID_NDK_HOME="$(find "$sdk/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n1)"
  export ANDROID_NDK_HOME
fi

adb="$sdk/platform-tools/adb"
[ -x "$adb" ] || adb="$(command -v adb || true)"
emulator="$sdk/emulator/emulator"
[ -x "$emulator" ] || emulator="$(command -v emulator || true)"
[ -n "$adb" ] && [ -x "$adb" ] || {
  echo "error: adb not found; install platform-tools or set ANDROID_HOME" >&2
  exit 1
}
[ -n "$emulator" ] && [ -x "$emulator" ] || {
  echo "error: emulator not found; install the emulator package or set ANDROID_HOME" >&2
  exit 1
}

# --- reuse a running emulator or boot one ----------------------------------
if [ -z "$serial" ]; then
  serial="$("$adb" devices | awk '$2=="device" && $1 ~ /^emulator-/ {print $1; exit}')"
fi

if [ -z "$serial" ]; then
  if [ -z "$avd" ]; then
    avd="$("$emulator" -list-avds | head -n1)"
  fi
  [ -n "$avd" ] || {
    echo "error: no AVD found; create one in Android Studio (Device Manager) or set EMULATOR_AVD" >&2
    exit 1
  }
  log="${TMPDIR:-/tmp}/guessgame-emulator.log"
  echo "==> starting emulator $avd"
  nohup "$emulator" -avd "$avd" -no-boot-anim -no-audio >"$log" 2>&1 &
  echo "   (emulator PID $!, log: $log)"
  echo "==> waiting for the emulator to boot"
  "$adb" -e wait-for-device
  for _ in $(seq 1 180); do
    boot="$("$adb" -e shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)"
    [ "$boot" = 1 ] && break
    sleep 2
  done
  [ "$boot" = 1 ] || {
    echo "error: emulator did not finish booting; see $log" >&2
    exit 1
  }
  serial="$("$adb" devices | awk '$2=="device" && $1 ~ /^emulator-/ {print $1; exit}')"
fi
[ -n "$serial" ] || {
  echo "error: no emulator device is connected" >&2
  exit 1
}

adb_args=(-s "$serial")
run_adb() { "$adb" "${adb_args[@]}" "$@"; }

# --- pick the ABI the emulator actually supports ---------------------------
abi="${ANDROID_ABI:-}"
if [ -z "$abi" ]; then
  abilist="$(run_adb shell getprop ro.product.cpu.abilist 2>/dev/null | tr -d '\r' || true)"
  case ",$abilist," in
    *,arm64-v8a,*) abi=arm64-v8a ;;
    *,x86_64,*) abi=x86_64 ;;
    *,armeabi-v7a,*) abi=armeabi-v7a ;;
    *,x86,*) abi=x86 ;;
  esac
fi
[ -n "$abi" ] || {
  echo "error: could not determine the emulator ABI; set ANDROID_ABI" >&2
  exit 1
}
case "$abi" in
  arm64-v8a) rust_target=aarch64-linux-android ;;
  x86_64) rust_target=x86_64-linux-android ;;
  armeabi-v7a) rust_target=armv7-linux-androideabi ;;
  x86) rust_target=i686-linux-android ;;
  *) rust_target="${abi}-linux-android" ;;
esac

# --- match local APK metadata to the installed app --------------------------
if [ "$no_build" = 0 ]; then
  app_version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo_root/Cargo.toml" | head -n1)"
  export APP_VERSION="${APP_VERSION:-$app_version}"
  if [ -z "${ANDROID_VERSION_CODE:-}" ]; then
    installed_code="$(run_adb shell dumpsys package "$app_id" 2>/dev/null | sed -n 's/.*versionCode=\([0-9][0-9]*\).*/\1/p' | head -n1 || true)"
    if [ -n "$installed_code" ]; then
      ANDROID_VERSION_CODE=$((installed_code + 1))
      echo "   installed version code $installed_code; building $ANDROID_VERSION_CODE"
    else
      ANDROID_VERSION_CODE=1
    fi
    export ANDROID_VERSION_CODE
  fi
fi

# --- build native library + APK --------------------------------------------
if [ "$variant" = debug ]; then
  cargo_flags=(build --lib)
  gradle_task=:app:assembleDebug
  apk="$repo_root/android/app/build/outputs/apk/debug/app-debug.apk"
else
  cargo_flags=(build --lib --release)
  gradle_task=:app:assembleRelease
  apk="$repo_root/android/app/build/outputs/apk/release/app-release.apk"
fi

if [ "$no_build" = 0 ]; then
  command -v cargo >/dev/null || {
    echo "error: cargo not found in PATH" >&2
    exit 1
  }
  command -v cargo-ndk >/dev/null || {
    echo "error: cargo-ndk not found; install with 'cargo install cargo-ndk --locked'" >&2
    exit 1
  }
  if command -v rustup >/dev/null; then
    rustup target add "$rust_target" >/dev/null
  fi

  echo "==> building native library ($abi, $variant)"
  (
    cd "$repo_root/mobile-rust"
    RUST_FONTCONFIG_DLOPEN=on cargo ndk -t "$abi" \
      -o ../android/app/src/main/jniLibs --platform 26 "${cargo_flags[@]}"
  )

  echo "==> assembling APK ($variant, $abi)"
  (cd "$repo_root/android" && ./gradlew --no-daemon -Pabi="$abi" "$gradle_task")
fi

[ -f "$apk" ] || {
  echo "error: APK not found: $apk (drop --no-build to build it)" >&2
  exit 1
}

# --- install and launch ----------------------------------------------------
echo "==> installing $apk"
# -d helps debuggable builds; release builds are not debuggable, so the version
# code above is raised to avoid a downgrade.
if ! install_result="$(run_adb install -r -d "$apk" 2>&1)"; then
  echo "$install_result" >&2
  echo "error: APK install failed" >&2
  exit 1
fi
if ! grep -qx 'Success' <<<"$install_result"; then
  echo "$install_result" >&2
  echo "error: ADB did not confirm installation; refusing to launch" >&2
  exit 1
fi

echo "==> launching $app_id"
run_adb shell am force-stop "$app_id" 2>/dev/null || true
run_adb shell am start -n "$app_id/.MainActivity" >/dev/null
echo "   (running on $serial)"

if [ "$logs" = 1 ]; then
  echo "==> streaming logcat (Ctrl-C to stop)"
  pid="$(run_adb shell pidof -s "$app_id" 2>/dev/null | tr -d '\r' || true)"
  if [ -n "$pid" ]; then
    exec "$adb" "${adb_args[@]}" logcat --pid="$pid"
  else
    exec "$adb" "${adb_args[@]}" logcat
  fi
fi

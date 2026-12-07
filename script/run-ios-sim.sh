#!/usr/bin/env bash
# Build the iOS app, install it into a simulator, and launch it.
#
#   script/run-ios-sim.sh [--release] [device]
#
# `device` is a simulator name or UDID. When omitted, an interactive picker is
# shown (or SIMULATOR_DEVICE is used, else the first available simulator).
# --release (or RELEASE=1) builds the Release configuration.
# --logs (or LOGS=1) streams the app's stdout/stderr afterwards.
#
# Env: SIMULATOR_DEVICE, APP_ID (default com.nicomua.guessgame), OPEN_SIMULATOR=0
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
app_id="${APP_ID:-com.nicomua.guessgame}"
device="${SIMULATOR_DEVICE:-}"
configuration=Debug
release="${RELEASE:-0}"
logs="${LOGS:-0}"

while [ $# -gt 0 ]; do
  case "$1" in
    --release) release=1 ;;
    --logs) logs=1 ;;
    -h | --help)
      sed -n '2,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    -*) echo "error: unknown option $1" >&2; exit 1 ;;
    *) device="$1" ;;
  esac
  shift
done
if [ "$release" = 1 ]; then
  configuration=Release
fi

for tool in xcodebuild xcrun xcodegen cargo; do
  command -v "$tool" >/dev/null || {
    echo "error: $tool not found in PATH" >&2
    exit 1
  }
done

# One line per available simulator: "<name> [<UDID>]".
list_simulators() {
  xcrun simctl list devices available |
    sed -n 's/^ *\(.*\) (\([0-9A-F-]\{36\}\)) .*/\1 [\2]/p'
}

find_udid() {
  case "$1" in
    *-*-*-*-*) # already a UDID
      if xcrun simctl list devices available | grep -q "($1)"; then
        echo "$1"
      fi
      ;;
    *)
      xcrun simctl list devices available |
        sed -n "s/^ *$1 (\([0-9A-F-]\{36\}\)) .*/\1/p" | head -n1
      ;;
  esac
}

find_name() {
  xcrun simctl list devices available |
    sed -n "s/^ *\(.*\) ($1) .*/\1/p" | head -n1
}

# Split a picked "<name> [<UDID>]" entry into the globals `udid` and `device_name`.
apply_entry() {
  local entry="$1"
  local id="${entry##*[}"
  udid="${id%%]*}"
  device_name="${entry% \[*}"
}

# Xcode's pre-build step shells out to cargo, which lives outside the GUI PATH.
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

echo "==> generating Xcode project"
(cd "$repo_root/ios" && xcodegen generate --spec project.yml)

udid=""
device_name=""
if [ -n "$device" ]; then
  udid="$(find_udid "$device")"
  if [ -z "$udid" ]; then
    echo "error: no available simulator named '$device'" >&2
    echo "available simulators:" >&2
    list_simulators | sed 's/^/  /' >&2
    exit 1
  fi
  device_name="$(find_name "$udid")"
elif [ ! -t 0 ]; then
  # Non-interactive (CI, pipes): fall back to the first available simulator.
  first="$(list_simulators | head -n1)"
  if [ -z "$first" ]; then
    echo "error: no available simulators; open Xcode › Settings › Components" >&2
    exit 1
  fi
  apply_entry "$first"
  echo "==> no device given and no terminal; using $device_name"
else
  sims=()
  while IFS= read -r line; do
    sims+=("$line")
  done < <(list_simulators)
  if [ "${#sims[@]}" -eq 0 ]; then
    echo "error: no available simulators; open Xcode › Settings › Components" >&2
    exit 1
  fi
  echo "available simulators:" >&2
  for i in "${!sims[@]}"; do
    printf '  %2d) %s\n' "$((i + 1))" "${sims[$i]}" >&2
  done
  while :; do
    printf 'select simulator [1-%d, Enter=1]: ' "${#sims[@]}" >&2
    read -r choice || choice=""
    [ -z "$choice" ] && choice=1
    if [[ "$choice" =~ ^[0-9]+$ ]] && [ "$choice" -ge 1 ] && [ "$choice" -le "${#sims[@]}" ]; then
      break
    fi
    echo "  invalid choice: $choice" >&2
  done
  apply_entry "${sims[$((choice - 1))]}"
fi

echo "==> booting $device_name ($udid)"
# Idempotent: reports "device is already booted" and succeeds if it is.
xcrun simctl boot "$udid" 2>/dev/null || true
# Show the simulator window when the GUI exists; newer Xcode has no Simulator.app,
# and headless booting + simctl launch works fine without it.
if [ "${OPEN_SIMULATOR:-1}" = 1 ]; then
  gui="$(xcode-select -p)/Applications/Simulator.app"
  if [ -d "$gui" ]; then
    open -a "$gui" --args -CurrentDeviceUDID "$udid" || true
  fi
fi
xcrun simctl bootstatus "$udid" -b >/dev/null

# Bring the simulator window to the front, raising it if it is already open
# behind other windows. Reused after launch, when the terminal has focus back.
bring_to_front() {
  local app_path="$1"
  [ -d "$app_path" ] || return 0
  open -a "$app_path" || true
  osascript -e "tell application \"$(basename "$app_path" .app)\" to activate" >/dev/null 2>&1 || true
}

if [ "${OPEN_SIMULATOR:-1}" = 1 ]; then
  bring_to_front "$(xcode-select -p)/Applications/Simulator.app"
  # Xcode 26+ ships no Simulator.app; DeviceHub shows the running simulator.
  bring_to_front /Applications/Xcode.app/Contents/Applications/DeviceHub.app
fi

echo "==> building $configuration for simulator ($udid)"
(cd "$repo_root/ios" && xcodebuild \
  -project GuessGame.xcodeproj \
  -scheme GuessGame \
  -configuration "$configuration" \
  -destination "id=$udid" \
  -derivedDataPath build \
  CODE_SIGNING_ALLOWED=NO \
  build | (xcrun xcbeautify --renderer terminal 2>/dev/null || cat))

app="$repo_root/ios/build/Build/Products/$configuration-iphonesimulator/GuessGame.app"
if [ ! -d "$app" ]; then
  echo "error: build did not produce $app" >&2
  exit 1
fi

echo "==> installing $app"
xcrun simctl install "$udid" "$app"

echo "==> launching $app_id"
xcrun simctl terminate "$udid" "$app_id" 2>/dev/null || true
if [ "$logs" = 1 ]; then
  # Runs in the foreground until the app exits, so it goes last.
  xcrun simctl launch --console-pty "$udid" "$app_id"
else
  xcrun simctl launch "$udid" "$app_id"
  echo "   (logs: xcrun simctl spawn $udid log stream --predicate 'subsystem == \"$app_id\"')"
fi

# Bring the simulator window back to the front after the build and launch.
if [ "${OPEN_SIMULATOR:-1}" = 1 ]; then
  bring_to_front "$(xcode-select -p)/Applications/Simulator.app"
  bring_to_front /Applications/Xcode.app/Contents/Applications/DeviceHub.app
fi

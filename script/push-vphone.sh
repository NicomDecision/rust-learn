#!/usr/bin/env bash
# Download the latest release .ipa and install it into the running vphone VM.
#
#   script/push-vphone.sh [APP.ipa] [--cid N]
#
# With no APP.ipa it downloads guess-game-ios-unsigned.ipa from the newest
# release into IPA_DIR, then runs (as in the vphone docs):
#
#   $VPHONE_LINUX/tools/install-ipa.py <ipa> --cid N
#
# Env:
#   VPHONE_LINUX  vphone-linux checkout next to this repo (default: ../vphone-linux)
#   IPA_DIR       where the release .ipa is cached (default: ../ios-device-ipa)
#   CID           guest vsock CID (default: 3)
#   REPO_SLUG     GitHub repo holding the release (default: NicomUA/rust-learn)
#   VPHONE_IPA    path to an existing .ipa (skips the download)
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
vphone="${VPHONE_LINUX:-$repo_root/../vphone-linux}"
ipa_dir="${IPA_DIR:-$repo_root/../ios-device-ipa}"
repo_slug="${REPO_SLUG:-NicomUA/rust-learn}"
asset="guess-game-ios-unsigned.ipa"
cid="${CID:-3}"
ipa=""

usage() {
  echo "usage: script/push-vphone.sh [APP.ipa] [--cid N]"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --cid)
      cid="${2:?--cid needs a value}"
      shift 2
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      ipa="$1"
      shift
      ;;
  esac
done
ipa="${ipa:-${VPHONE_IPA:-}}"

if [ ! -d "$vphone" ]; then
  echo "error: vphone-linux not found at $vphone" >&2
  echo "expected it next to this repo; clone it there or set VPHONE_LINUX" >&2
  exit 1
fi
installer="$vphone/tools/install-ipa.py"
[ -x "$installer" ] || {
  echo "error: $installer not found or not executable" >&2
  exit 1
}

if [ -z "$ipa" ]; then
  mkdir -p "$ipa_dir"
  ipa="$ipa_dir/$asset"
  echo "==> downloading latest $asset from $repo_slug"
  url="$(
    curl -fsSL "https://api.github.com/repos/$repo_slug/releases/latest" |
      python3 -c '
import json, sys
assets = json.load(sys.stdin).get("assets", [])
print(next((a["browser_download_url"] for a in assets if a["name"] == sys.argv[1]), ""))
' "$asset"
  )"
  if [ -z "$url" ]; then
    echo "error: no $asset asset in the latest $repo_slug release" >&2
    exit 1
  fi
  curl -fL --retry 3 -o "$ipa.part" "$url"
  mv "$ipa.part" "$ipa"
fi
[ -f "$ipa" ] || {
  echo "error: IPA not found: $ipa" >&2
  exit 1
}

# install-ipa.py connects lazily and can wait minutes when the VM is down, so
# fail fast with a health check when the vphone tools are available.
if command -v socat >/dev/null && [ -x "$vphone/tools/vphoned.sh" ]; then
  if ! VPHONED_TIMEOUT=5 "$vphone/tools/vphoned.sh" -c "$cid" GET /v1/health >/dev/null 2>&1; then
    echo "error: vphone VM not reachable on CID $cid (boot it with run-vphone.sh first)" >&2
    exit 1
  fi
fi

exec "$installer" "$ipa" --cid "$cid"

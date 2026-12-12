#!/usr/bin/env bash
# Install guess-game from the latest GitHub release.
#
#   /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/NicomDecision/rust-learn/HEAD/script/install.sh)"
#
# Options:
#   --prefix DIR   install to DIR/bin (default: $PREFIX, else ~/.local)
#   --uninstall    remove the installed binary
#   -h, --help     show this help
set -euo pipefail

repo="NicomDecision/rust-learn"
bin="guess-game"
prefix="${PREFIX:-$HOME/.local}"
prefix_explicit=0
[ -n "${PREFIX:-}" ] && prefix_explicit=1
uninstall=0

if [ -t 1 ] && [ "${TERM:-}" != "dumb" ]; then
  c_reset=$'\033[0m'
  c_bold=$'\033[1m'
  c_dim=$'\033[2m'
  c_cyan=$'\033[36m'
  c_green=$'\033[32m'
  c_yellow=$'\033[33m'
  show_progress=1
else
  c_reset="" c_bold="" c_dim="" c_cyan="" c_green="" c_yellow=""
  show_progress=0
fi

say() { printf '%s\n' "$*"; }
ok() { say "✅ ${c_green}$*${c_reset}"; }
fail() {
  printf '\n❌ %s\n' "$*" >&2
  exit 1
}

human_size() {
  local b=${1:-0}
  if [ "$b" -lt 1024 ]; then
    printf '%s B' "$b"
  elif [ "$b" -lt 1048576 ]; then
    printf '%s KB' "$((b / 1024))"
  else
    printf '%s.%s MB' "$((b / 1048576))" "$(((b % 1048576) * 10 / 1048576))"
  fi
}

repeat() {
  local n=$1 s=$2 out=""
  while [ "$n" -gt 0 ]; do
    out+="$s"
    n=$((n - 1))
  done
  printf '%s' "$out"
}

progress_render() {
  local cur=$1 total=$2 width=28 pct=0 filled=0
  if [ "$total" -gt 0 ]; then
    pct=$((cur * 100 / total))
    [ "$pct" -gt 100 ] && pct=100
    filled=$((pct * width / 100))
    [ "$filled" -lt 0 ] && filled=0
    [ "$filled" -gt "$width" ] && filled=$width
    printf '\r  ⬇️  [%s%s] %3d%%  %s / %s\033[K' \
      "$(repeat "$filled" '█')" "$(repeat "$((width - filled))" '░')" \
      "$pct" "$(human_size "$cur")" "$(human_size "$total")"
  else
    printf '\r  ⬇️  %s downloaded\033[K' "$(human_size "$cur")"
  fi
}

usage() {
  cat <<'EOF'
Install guess-game from the latest GitHub release.

  install.sh [--prefix DIR] [--uninstall]

Options:
  --prefix DIR   install to DIR/bin (default: $PREFIX, else ~/.local)
  --uninstall    remove the installed binary
  -h, --help     show this help
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --prefix)
      prefix="${2:?--prefix needs a value}"
      prefix_explicit=1
      shift
      ;;
    --uninstall) uninstall=1 ;;
    -h | --help)
      usage
      exit 0
      ;;
    *) fail "unknown option $1" ;;
  esac
  shift
done

prefix="${prefix%/}"
bin_dir="$prefix/bin"
dest="$bin_dir/$bin"

if [ "$uninstall" = 1 ]; then
  if [ -e "$dest" ]; then
    rm -f "$dest" || fail "cannot remove $dest; rerun with sudo"
    ok "Removed $dest 👋"
  else
    say "ℹ️  Not installed: $dest"
  fi
  exit 0
fi

platform="$(uname -s)"
arch="$(uname -m)"

case "$platform:$arch" in
  Linux:x86_64 | Linux:amd64) asset="$bin-linux" ;;
  Darwin:arm64 | Darwin:x86_64) asset="$bin-macos" ;;
  Linux:aarch64 | Linux:arm64)
    fail "no Linux ARM build yet; build from source: https://github.com/$repo#build-and-run"
    ;;
  *)
    fail "unsupported platform: $platform $arch"
    ;;
esac

url="https://github.com/$repo/releases/latest/download/$asset"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/guess-game.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

say ""
say "🚀 ${c_bold}guess-game${c_reset} installer"
say "   🖥️  ${platform} ${arch}"
say "   📦 ${c_dim}$url${c_reset}"
say ""

total=0
if [ "$show_progress" = 1 ] && command -v curl >/dev/null; then
  total=$(curl -fsSIL --proto '=https' --tlsv1.2 "$url" 2>/dev/null |
    tr -d '\r' | awk 'tolower($1) == "content-length:" { v = $2 } END { print v + 0 }' || true)
  [ "${total:-0}" -gt 0 ] 2>/dev/null || total=0
fi

download() {
  local url=$1 out=$2 pid cur
  : >"$out"
  if command -v curl >/dev/null; then
    curl -fsSL --proto '=https' --tlsv1.2 -o "$out" "$url" 2>/dev/null &
  elif command -v wget >/dev/null; then
    wget -qO "$out" "$url" 2>/dev/null &
  else
    fail "curl or wget is required to download"
  fi
  pid=$!

  if [ "$show_progress" = 1 ]; then
    while kill -0 "$pid" 2>/dev/null; do
      cur=$(( $(wc -c <"$out" 2>/dev/null || printf 0) ))
      progress_render "$cur" "$total"
      sleep 0.1
    done
  fi

  if ! wait "$pid"; then
    [ "$show_progress" = 1 ] && printf '\r\033[K'
    fail "download failed: $url"
  fi

  cur=$(( $(wc -c <"$out" 2>/dev/null || printf 0) ))
  if [ "$show_progress" = 1 ]; then
    [ "$total" -gt 0 ] || total=$cur
    progress_render "$cur" "$total"
    printf '\n'
  fi
  downloaded_size=$cur
}

downloaded_size=0
download "$url" "$tmp/$bin"
chmod +x "$tmp/$bin"
ok "Downloaded $(human_size "$downloaded_size")"

say "🔍 Verifying the binary runs…"
if ! "$tmp/$bin" --help >/dev/null 2>&1; then
  fail "downloaded binary failed to run; see https://github.com/$repo#requirements"
fi
ok "Binary verified"

mkdir -p "$bin_dir" 2>/dev/null ||
  fail "cannot create $bin_dir; rerun with sudo or pass --prefix DIR"
[ -w "$bin_dir" ] ||
  fail "$bin_dir is not writable; rerun with sudo or pass --prefix DIR"

# Remove first: overwriting a running binary fails with ETXTBSY on Linux.
rm -f "$dest"
install -m 755 "$tmp/$bin" "$dest"

path_status="none"
rc_file=""

ensure_path() {
  case ":$PATH:" in
    *":$bin_dir:"*)
      path_status="already"
      return 0
      ;;
  esac

  local shell_name
  shell_name="${SHELL:-}"
  shell_name="${shell_name##*/}"

  case "$shell_name" in
    zsh)
      rc_file="${ZDOTDIR:-$HOME}/.zshrc"
      ;;
    bash)
      if [ "$platform" = Darwin ]; then
        for f in "$HOME/.bash_profile" "$HOME/.bashrc" "$HOME/.profile"; do
          [ -f "$f" ] && rc_file="$f" && break
        done
        [ -n "$rc_file" ] || rc_file="$HOME/.bash_profile"
      else
        for f in "$HOME/.bashrc" "$HOME/.profile"; do
          [ -f "$f" ] && rc_file="$f" && break
        done
        [ -n "$rc_file" ] || rc_file="$HOME/.bashrc"
      fi
      ;;
    *)
      if [ -f "$HOME/.profile" ]; then
        rc_file="$HOME/.profile"
      else
        path_status="manual"
        return 0
      fi
      ;;
  esac

  if [ -f "$rc_file" ] && grep -Fq "$bin_dir" "$rc_file"; then
    path_status="already"
    return 0
  fi
  if [ -e "$rc_file" ] && [ ! -w "$rc_file" ]; then
    path_status="manual"
    return 0
  fi

  if {
    printf '\n# Added by the guess-game installer\n'
    printf 'export PATH="%s:$PATH"\n' "$bin_dir"
  } >>"$rc_file" 2>/dev/null; then
    path_status="added"
  else
    rc_file=""
    path_status="manual"
  fi
}

if [ "$prefix_explicit" = 1 ]; then
  case ":$PATH:" in
    *":$bin_dir:"*) path_status="already" ;;
    *) path_status="manual" ;;
  esac
else
  ensure_path
fi

say ""
ok "${c_bold}guess-game is installed! 🎉${c_reset}"
say "   📦 ${c_dim}$dest${c_reset}"

say ""
case "$path_status" in
  added)
    say "🧭 ${c_bold}One more step: activate PATH${c_reset}"
    say "   Added ${c_cyan}$bin_dir${c_reset} to ${c_cyan}$rc_file${c_reset}."
    say "   Restart your terminal, or run:"
    say "     ${c_dim}source \"$rc_file\"${c_reset}"
    ;;
  already)
    say "🧭 ${c_green}PATH is ready${c_reset} — ${c_dim}$bin_dir${c_reset}"
    ;;
  manual)
    say "🧭 ${c_yellow}Add the install dir to PATH${c_reset}"
    say "   Add this line to your shell profile:"
    say "     ${c_dim}export PATH=\"$bin_dir:\$PATH\"${c_reset}"
    ;;
esac

say ""
say "🎮 ${c_bold}Play now:${c_reset}"
say "   ${c_cyan}guess-game${c_reset}              ${c_dim}# 🖥️  desktop GUI${c_reset}"
say "   ${c_cyan}guess-game --cli${c_reset}        ${c_dim}# ⌨️  terminal UI${c_reset}"
say "   ${c_cyan}guess-game --level hard${c_reset} ${c_dim}# 🚀 skip the difficulty menu${c_reset}"
say ""
say "🗑️  Uninstall any time: ${c_dim}install.sh --uninstall${c_reset}"
say "💡 Docs: https://github.com/$repo"
say ""

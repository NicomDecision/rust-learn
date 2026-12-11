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
    *) echo "error: unknown option $1" >&2; exit 1 ;;
  esac
  shift
done

prefix="${prefix%/}"
bin_dir="$prefix/bin"
dest="$bin_dir/$bin"

if [ "$uninstall" = 1 ]; then
  if [ -e "$dest" ]; then
    rm -f "$dest" || {
      echo "error: cannot remove $dest; rerun with sudo" >&2
      exit 1
    }
    echo "removed $dest"
  else
    echo "not installed: $dest"
  fi
  exit 0
fi

platform="$(uname -s)"
arch="$(uname -m)"

case "$platform:$arch" in
  Linux:x86_64 | Linux:amd64) asset="$bin-linux" ;;
  Darwin:arm64 | Darwin:x86_64) asset="$bin-macos" ;;
  Linux:aarch64 | Linux:arm64)
    echo "error: no Linux ARM build; build from source: https://github.com/$repo#build-and-run" >&2
    exit 1
    ;;
  *)
    echo "error: unsupported platform: $platform $arch" >&2
    exit 1
    ;;
esac

url="https://github.com/$repo/releases/latest/download/$asset"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/guess-game.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

echo "==> downloading $url"
if command -v curl >/dev/null; then
  curl -fsSL --proto '=https' --tlsv1.2 -o "$tmp/$bin" "$url"
elif command -v wget >/dev/null; then
  wget -qO "$tmp/$bin" "$url"
else
  echo "error: curl or wget is required" >&2
  exit 1
fi
chmod +x "$tmp/$bin"

# A broken download or missing system libraries must not replace a working install.
if ! "$tmp/$bin" --help >/dev/null; then
  echo "error: downloaded binary failed to run; see https://github.com/$repo#requirements" >&2
  exit 1
fi

mkdir -p "$bin_dir" 2>/dev/null || {
  echo "error: cannot create $bin_dir; rerun with sudo or pass --prefix DIR" >&2
  exit 1
}
[ -w "$bin_dir" ] || {
  echo "error: $bin_dir is not writable; rerun with sudo or pass --prefix DIR" >&2
  exit 1
}

# Remove first: overwriting a running binary fails with ETXTBSY on Linux.
rm -f "$dest"
install -m 755 "$tmp/$bin" "$dest"

path_note() {
  echo "note: $bin_dir is not in PATH; add it with:"
  echo "  export PATH=\"$bin_dir:\$PATH\""
}

ensure_path() {
  case ":$PATH:" in
    *":$bin_dir:"*) return 0 ;;
  esac

  local shell_name rc
  shell_name="${SHELL:-}"
  shell_name="${shell_name##*/}"
  rc=""

  case "$shell_name" in
    zsh)
      rc="${ZDOTDIR:-$HOME}/.zshrc"
      ;;
    bash)
      if [ "$platform" = Darwin ]; then
        for f in "$HOME/.bash_profile" "$HOME/.bashrc" "$HOME/.profile"; do
          [ -f "$f" ] && rc="$f" && break
        done
        [ -n "$rc" ] || rc="$HOME/.bash_profile"
      else
        for f in "$HOME/.bashrc" "$HOME/.profile"; do
          [ -f "$f" ] && rc="$f" && break
        done
        [ -n "$rc" ] || rc="$HOME/.bashrc"
      fi
      ;;
    *)
      if [ -f "$HOME/.profile" ]; then
        rc="$HOME/.profile"
      else
        path_note
        return 0
      fi
      ;;
  esac

  if [ -f "$rc" ] && grep -Fq "$bin_dir" "$rc"; then
    echo "note: $bin_dir is already configured in $rc; restart your shell to use it"
    return 0
  fi
  if [ -e "$rc" ] && [ ! -w "$rc" ]; then
    path_note
    return 0
  fi

  if {
    printf '\n# Added by the guess-game installer\n'
    printf 'export PATH="%s:$PATH"\n' "$bin_dir"
  } >>"$rc" 2>/dev/null; then
    echo "added $bin_dir to PATH in $rc"
    echo "restart your shell or run: source \"$rc\""
  else
    path_note
  fi
}

echo "installed $dest"
if [ "$prefix_explicit" = 1 ]; then
  case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) path_note ;;
  esac
else
  ensure_path
fi

echo "run: guess-game        # desktop GUI"
echo "     guess-game --cli  # terminal UI"

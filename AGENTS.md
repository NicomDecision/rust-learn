# AGENTS.md

Guidance for AI coding agents working in this repository.

## Project

Number-guessing game (`guess-game`) with two frontends sharing one game core:

- **Desktop GUI** — GPUI Kit, the default.
- **Terminal CLI** — Ratatui + crossterm, selected with `--cli`.

Rust 2024 edition, requires Rust 1.85+.

## Crates

Two independent crates, not a single Cargo workspace:

- `Cargo.toml` (root) — package `guess-game`, desktop binary.
- `mobile-rust/Cargo.toml` — package `guess-game-android`, a `cdylib`/`staticlib` for the Android and iOS hosts.

The root crate and `mobile-rust` are separate. Run Cargo commands in each directory (or use `--manifest-path`) as needed.

## Commands

```bash
# Build / run desktop (GUI is default)
cargo build
cargo run
cargo run -- --cli           # CLI frontend
cargo run -- --limit 3       # skip difficulty menu (1-10)

# Tests
cargo test                                        # desktop game + interfaces
cargo test --manifest-path mobile-rust/Cargo.toml # mobile native library

# Lint / format
cargo clippy --all-targets -- -D warnings
cargo fmt --all
```

## Code style

- 2-space indentation (see `rustfmt.toml`).
- `cargo fmt` before committing; `cargo clippy` must stay clean.

## Structure

```
src/
  main.rs            # entry point, clap args, GUI default / --cli dispatch
  lib.rs             # exports cli, game, gui
  game.rs            # game logic (GameState, modes) + unit tests
  gui.rs             # GPUI Kit desktop frontend
  gui_theme.rs       # color palette
  cli.rs             # Ratatui terminal frontend
  splash_title.txt   # rendered title asset
mobile-rust/
  src/lib.rs         # android_main + iOS register_app entry points
  src/mobile_gui.rs  # touch-first mobile frontend
  src/game.rs        # mobile copy of game logic
  src/gui_theme.rs   # mobile theme
android/             # Gradle APK host
ios/                 # XcodeGen + UIKit host
.github/workflows/   # test.yml, release.yml
```

## Conventions and gotchas

- Game logic lives in `src/game.rs`; the CLI and GUI consume it, they do not reimplement it.
- Desktop GUI uses `gpui-kit` 0.12.0. `mobile-rust` is pinned to a `gpui-pre`/`gpui-kit` git revision for the experimental mobile backend — do not bump mobile deps casually.
- Android builds only `arm64-v8a`; x86_64 emulators are unsupported.
- iOS build/package requires macOS + Xcode 15+. Linux CI only cross-checks the iOS Rust target.
- CI: `.github/workflows/test.yml` runs desktop, Android, and iOS cross-checks; `release.yml` bumps the patch version and builds Linux/macOS/Android/iOS artifacts on push to `main`.
- Version bumps are automated in `release.yml`; do not bump `Cargo.toml` version by hand on `main`.

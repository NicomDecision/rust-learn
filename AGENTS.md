# AGENTS.md

Guidance for AI coding agents working in this repository.

## Project

Number-guessing game (`guess-game`) with three frontends over one game core:

- **Desktop GUI** — GPUI Kit, default.
- **Terminal CLI** — Ratatui + crossterm, selected with `--cli`.
- **Mobile touch UI** — `mobile-rust`, hosted by Android and iOS.

Levels: Easy 1–10, Medium 1–50, Hard 1–100. The GUI and mobile show 10 choices each turn: Easy is fixed 1–10; Medium/Hard show 10 random numbers including the secret, and a wrong guess excludes that number and reshuffles. The CLI accepts any typed number in range.

Rust 2024 edition; use current stable Rust. The minimum supported Rust version is not verified.

## Crates

Two independent crates, not a Cargo workspace:

- `Cargo.toml` (root) — package `guess-game`, desktop + CLI binary.
- `mobile-rust/Cargo.toml` — package `guess-game-android`, a `cdylib`/`staticlib` for Android and iOS.

Run Cargo commands in each directory or use `--manifest-path`.

`mobile-rust/src/game.rs` and `mobile-rust/src/gui_theme.rs` are symlinks into root `src/`. Edit the root files; do not replace the symlinks with copies.

## Commands

```bash
# Build / run desktop (GUI is default)
cargo build
cargo run
cargo run -- --cli
cargo run -- --level hard    # skip menu: easy | medium | hard

# Tests
cargo test
cargo test --manifest-path mobile-rust/Cargo.toml
cargo test --manifest-path mobile-rust/Cargo.toml --features test-support  # headless GPUI layout test
./android/gradlew -p android :app:testDebugUnitTest

# Lint / format
cargo clippy --all-targets -- -D warnings
cargo clippy --manifest-path mobile-rust/Cargo.toml --all-targets -- -D warnings
cargo fmt --all

# Android build (arm64 only)
(cd mobile-rust && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs --platform 26 build --lib --release)
./android/gradlew -p android :app:assembleDebug

# iOS project (macOS)
(cd ios && xcodegen generate --spec project.yml)
xcodebuild -project ios/GuessGame.xcodeproj -scheme GuessGame -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO build
```

## Code style

- 2-space indentation (see `rustfmt.toml`).
- `cargo fmt` before committing; `cargo clippy` must stay clean.
- Comments stay short and sparse: explain non-obvious intent, constraints, or tradeoffs only. Do not narrate the code or write long doc blocks.

## Structure

```
src/
  main.rs            # entry point, clap args, GUI default / --cli dispatch
  lib.rs             # exports cli, game, gui
  game.rs            # game logic (GameState, modes, buttons) + unit tests
  gui.rs             # GPUI Kit desktop frontend
  gui_theme.rs       # color palette
  cli.rs             # Ratatui terminal frontend
  splash_title.txt   # rendered title asset
mobile-rust/
  src/lib.rs         # Android/iOS entry points, bundled fonts, iOS panic guard
  src/mobile_gui.rs  # touch-first mobile frontend, theme toggle, coin celebration
  src/game.rs        # symlink -> ../../src/game.rs
  src/gui_theme.rs   # symlink -> ../../src/gui_theme.rs
  assets/fonts/      # DejaVu Sans Mono
android/             # Gradle APK host (minSdk 26, target 35, arm64-v8a)
ios/                 # XcodeGen + UIKit host
.github/actions/     # setup, build-android, build-ios composites
.github/workflows/   # test.yml, release.yml
```

## Conventions and gotchas

- Game logic lives in `src/game.rs`; all frontends consume it. Do not reimplement rules in a UI.
- `mobile-rust/src/lib.rs` allows dead code on non-mobile host builds so mobile UI modules compile on Linux. Do not remove that attribute.
- Desktop GUI uses `gpui-kit` 0.12.0. `mobile-rust` pins `gpui-pre` 0.3.10 and `gpui-kit`/`gpui-mobile` git revisions for the experimental mobile backend. Do not bump mobile deps casually.
- Android requires JDK 17, minSdk 26, compile/target SDK 35, and NDK 27.2.12479018. Build only `arm64-v8a`; x86_64 emulators are unsupported. `RUST_FONTCONFIG_DLOPEN=on` is required for the native build.
- Android uses AGP 8.9.2 with Gradle 8.11.1. Release signing accepts all four `ANDROID_SIGNING_STORE_FILE`, `ANDROID_SIGNING_STORE_PASSWORD`, `ANDROID_SIGNING_KEY_ALIAS`, and `ANDROID_SIGNING_KEY_PASSWORD` environment variables, or none (debug signing for local/PR builds). Partial/blank signing configuration fails. Set `APP_VERSION` to override the Gradle `versionName`.
- Release CI must decode the persistent `ANDROID_KEYSTORE_BASE64` secret into a temporary keystore and map `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD` to the corresponding Gradle signing variables above. Forward secrets explicitly through reusable workflows; keep them out of PR builds and delete the temporary keystore afterward. See README for setup and migration from old random debug keys; never generate a fresh release key per runner.
- Waydroid deployment requires a connected ADB device (`ANDROID_SERIAL` selects it). Launch only after ADB confirms the APK update succeeded; package presence alone can match an older install.
- Android back gesture requires a second back swipe within 2 seconds to exit (API 34+).
- iOS build/package requires macOS + Xcode 15+. `ios/project.yml` runs `cargo build` as a pre-build step for device and simulator. Linux CI only cross-checks `aarch64-apple-ios` without `os-logging`.
- Mobile UI follows the system theme until the user toggles it. Animations are skipped when `reduce_motion` is enabled.
- CI: `.github/workflows/test.yml` runs desktop tests, mobile tests, iOS cross-check, APK build, and unsigned IPA build. PR runs cancel superseded runs. `release.yml` calls tests with `skip-mobile-builds`, bumps the patch version, builds Linux/macOS/APK/IPA artifacts, then creates the tag and publishes the release only after all builds succeed.
- Version bumps are automated in `release.yml`; do not bump `Cargo.toml` version by hand on `main`.

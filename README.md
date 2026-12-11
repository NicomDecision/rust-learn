# Guess the Number

```bash
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/NicomDecision/rust-learn/HEAD/script/install.sh)"
```

Run `guess-game` for the desktop GUI or `guess-game --cli` for the terminal UI. The installer downloads the latest Linux (x86_64) or macOS (Intel and Apple Silicon) release into `~/.local/bin` and adds it to your shell profile when needed; restart your shell after the first install. Use `--prefix DIR` or `PREFIX` to change the location, and `--uninstall` to remove the binary.

One binary, two frontends:

- **Desktop GUI** — GPUI Kit, default.
- **Terminal CLI** — Ratatui, run with `--cli`.

![Guess the Number](assets/game.png)

## Game

| Level  | Range |
| ------ | ----- |
| Easy   | 1–10  |
| Medium | 1–50  |
| Hard   | 1–100 |

Each turn shows 10 choices (20 on Hard in the GUI and mobile; the CLI accepts any typed number):

- **Easy** always shows 1–10.
- **Medium** shows 10 random numbers from the range; **Hard** shows 20. The secret is always included. A wrong guess removes that number and reshuffles the choices.

Win by picking the secret. Wrong picks report too high or too low. Fewer attempts is better.

Menu: arrow keys or `j`/`k`, then `Enter`. In game: click/tap a choice, or type one of the shown numbers in the CLI and press `Enter`. `Esc` quits.

Skip the difficulty menu with `--level` (`-l`):

```bash
cargo run -- --level hard
cargo run -- --cli --level hard
```

## Requirements

- Rust 1.88+ (2024 edition).
- Linux desktop build: `libfontconfig1-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev`.

## Build and run

```bash
cargo build --release
cargo run                    # GUI
cargo run -- --cli           # CLI
```

Binary: `target/release/guess-game`.

## Android

Touch-first GPUI frontend in `mobile-rust`, packaged by Gradle in `android/`.

Requires JDK 17, Android SDK 35, Build-Tools 35.0.0, NDK 27.2.12479018, and an ARM64 device or emulator.

Install the SDK packages and tools:

```bash
sdkmanager --licenses
sdkmanager \
  "platform-tools" \
  "platforms;android-35" \
  "build-tools;35.0.0" \
  "ndk;27.2.12479018" \
  "emulator" \
  "system-images;android-35;google_apis;arm64-v8a"

export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export PATH="$PATH:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin"

rustup target add aarch64-linux-android
cargo install cargo-ndk --locked
```

Build, boot an emulator, install, and launch in one step:

```bash
script/run-android-emulator.sh                 # first available AVD, release build
script/run-android-emulator.sh --debug Pixel_10_Pro
script/run-android-emulator.sh --no-build --logs  # reuse running emulator/APK, stream logcat
```

It reuses an already-running emulator, derives the ABI from the device, and picks the AVD from `--avd`/`EMULATOR_AVD` (or the first one). `--debug` builds a debug APK; the default is release.

Build the native library, then install the debug APK:

```bash
(cd mobile-rust && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs --platform 26 build --lib --release)
./android/gradlew -p android :app:installDebug
"$ANDROID_HOME/platform-tools/adb" shell monkey -p com.nicomua.guessgame 1
```

Build and install the release variant:

```bash
(cd mobile-rust && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs --platform 26 build --lib --release)
./android/gradlew -p android :app:assembleRelease
"$ANDROID_HOME/platform-tools/adb" install -r android/app/build/outputs/apk/release/app-release.apk
```

The release APK uses Android's debug signing key. It is not update-compatible across CI runs; configure a private key for distribution. Set `APP_VERSION` to override the Gradle `versionName`.

APKs are written to `android/app/build/outputs/apk/`. The build supports only `arm64-v8a`; x86_64 emulators do not work. GitHub Releases include `guess-game-android-arm64.apk`.

## iOS

Requires macOS, Xcode 15+, XcodeGen, and iOS 16+ on the target. The Xcode project runs the Rust static-library build as a pre-build step for device and Apple Silicon simulator targets. Intel simulators are not supported.

Set up once:

```bash
brew install xcodegen
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
(cd ios && xcodegen generate --spec project.yml)
```

Build and run in the simulator (one step: generates the project, boots the simulator, builds, installs, launches):

```bash
script/run-ios-sim.sh                 # first available device matching SIMULATOR_DEVICE, default "iPhone 16"
script/run-ios-sim.sh "iPhone 18 Pro"  # or a UDID
script/run-ios-sim.sh --release --logs "iPhone 18 Pro"
```

Equivalent by hand:

```bash
xcodebuild -project ios/GuessGame.xcodeproj \
  -scheme GuessGame \
  -destination 'generic/platform=iOS Simulator' \
  -derivedDataPath ios/build \
  CODE_SIGNING_ALLOWED=NO build
xcrun simctl boot "iPhone 15"   # any available simulator; skip if already booted
# No standalone Simulator.app on Xcode 26+; simctl works headless, or open
# "$(xcode-select -p)/Applications/Simulator.app" where it still exists.
xcrun simctl install booted ios/build/Build/Products/Debug-iphonesimulator/GuessGame.app
xcrun simctl launch booted com.nicomua.guessgame
```

Build for a device (unsigned):

```bash
xcodebuild -project ios/GuessGame.xcodeproj \
  -scheme GuessGame \
  -destination 'generic/platform=iOS' \
  CODE_SIGNING_ALLOWED=NO build
```

To run on a physical iPhone, open `ios/GuessGame.xcodeproj` in Xcode, pick your team under Signing & Capabilities, and run. The project disables signing by default, so enable it there.

Re-run `xcodegen generate` after editing `ios/project.yml`; the generated `.xcodeproj` is derived from it.

Linux can run the mobile tests and cross-check the iOS device target, but cannot package or run the app:

```bash
cargo test --manifest-path mobile-rust/Cargo.toml
cargo check --manifest-path mobile-rust/Cargo.toml \
  --lib --target aarch64-apple-ios
```

GitHub Releases include `guess-game-ios-simulator.zip` for Apple Silicon simulators. Unzip it, then:

```bash
xcrun simctl install booted GuessGame.app
xcrun simctl launch booted com.nicomua.guessgame
```

Releases also include an unsigned device IPA, which will not install on a simulator. It needs Apple code signing before installing on an iPhone and is not a TestFlight archive.

## Testing

```bash
cargo test
cargo test --manifest-path mobile-rust/Cargo.toml
cargo test --manifest-path mobile-rust/Cargo.toml --features test-support
./android/gradlew -p android :app:testDebugUnitTest
```

## Project structure

```
src/
  main.rs            # args; GUI default / --cli dispatch
  lib.rs             # exports cli, game, gui
  game.rs            # game logic + unit tests
  gui.rs             # GPUI Kit desktop frontend
  gui_theme.rs       # palette
  cli.rs             # Ratatui frontend
  splash_title.txt   # title art

mobile-rust/
  src/lib.rs         # Android/iOS entry points, fonts, iOS panic guard
  src/mobile_gui.rs  # touch-first mobile frontend
  src/game.rs        # symlink to ../../src/game.rs
  src/gui_theme.rs   # symlink to ../../src/gui_theme.rs
  assets/fonts/      # bundled DejaVu Sans Mono

android/             # Gradle APK host (minSdk 26, target 35)
ios/                 # XcodeGen + UIKit host
.github/
  actions/           # setup, build-android, build-ios
  workflows/         # test.yml, release.yml
```

## Dependencies

- `rand`, `clap`, `crossterm`, `ratatui`
- `gpui-kit` 0.12.0 for desktop
- `mobile-rust`: pinned `gpui-pre`, `gpui-kit`, and `gpui-mobile` versions for the experimental mobile backend

# Guess the Number

One binary provides **two interfaces** for the number-guessing game:

- **Desktop GUI** built with GPUI Kit (default).
- **Terminal CLI** built with Ratatui.

To run the CLI interface, use the `--cli` flag.

![Guess the Number](assets/game.png)

## How to Play

1. Choose your difficulty with the arrow keys (or `j`/`k`) and `Enter`:
   - **Easy**: Guess 1 number (0-10)
   - **Medium**: Guess 5 numbers (0-10)
   - **Hard**: Guess 10 numbers (0-10)
2. Enter your guess (0-10) and press `Enter`.
3. The game tells you if a guess is wrong, already guessed, or how many numbers are left.
4. Guess all numbers to win! Press `Esc` at any time to quit.

Numbers are picked randomly at the start of each game, and every number in a game is unique.

Skip the difficulty menu with `--limit` (`-l`), from `1` to `10`:

```bash
# GUI (default)
cargo run -- --limit 3

# CLI
cargo run -- --cli --limit 3
```

## Requirements

- Rust 1.85+ (2024 edition)

## Build & Run

```bash
# Build the binary (includes both interfaces)
cargo build --release

# Run the GUI (default)
cargo run

# Run the CLI
cargo run -- --cli
```

Or run directly:

```bash
./target/release/guess-game
```

## Android

The Android app uses the GPUI mobile host and a touch-first game screen. The steps below target Linux.

### Install tools

1. Install Java 17:

   ```bash
   sudo apt update
   sudo apt install openjdk-17-jdk
   ```

2. Install [Android Studio](https://developer.android.com/studio). In **Tools > SDK Manager**, install:
   - Android SDK Platform 35
   - Android SDK Build-Tools 35.0.0
   - NDK (Side by side) 27.2.12479018
   - Android SDK Command-line Tools (latest)
   - Android Emulator

   Or install these packages with `sdkmanager` after installing the command-line tools:

   ```bash
   sdkmanager --licenses
   sdkmanager \
     "platform-tools" \
     "platforms;android-35" \
     "build-tools;35.0.0" \
     "ndk;27.2.12479018" \
     "emulator" \
     "system-images;android-35;google_apis;arm64-v8a"
   ```

3. Set the SDK environment variables. Change the path if your SDK is elsewhere:

   ```bash
   export ANDROID_HOME="$HOME/Android/Sdk"
   export ANDROID_SDK_ROOT="$ANDROID_HOME"
   export PATH="$PATH:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin"
   ```

   Add these lines to `~/.bashrc` to keep them in new terminals. Accept SDK licenses with `sdkmanager --licenses` if not already done.

4. Install the Rust Android target and `cargo-ndk`:

   ```bash
   rustup target add aarch64-linux-android
   cargo install cargo-ndk --locked
   ```

### Build, install, and launch

Create and start an **ARM64 (`arm64-v8a`) emulator** in Android Studio's **Device Manager**, or connect an ARM64 Android device with USB debugging enabled. Check that Android sees it:

```bash
"$ANDROID_HOME/platform-tools/adb" devices
```

Build the Rust library, package the debug APK, and install it on the connected emulator or device:

```bash
(cd mobile-rust && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs --platform 26 build --lib --release)
./android/gradlew -p android :app:installDebug
```

Launch it from the Android app launcher, or run:

```bash
"$ANDROID_HOME/platform-tools/adb" shell monkey -p com.nicomua.guessgame 1
```

To only build the APK without installing it, use `./android/gradlew -p android :app:assembleDebug`. The APK is written to `android/app/build/outputs/apk/debug/app-debug.apk`; install it later with `"$ANDROID_HOME/platform-tools/adb" install -r android/app/build/outputs/apk/debug/app-debug.apk`. GitHub Releases include the same APK as `guess-game-android-arm64.apk`. This debug APK is for sideloading and testing, not Google Play distribution.

`:app:install` is not a task. Gradle only provides `:app:installDebug` here; use these commands to build and install the non-debuggable release variant:

```bash
(cd mobile-rust && RUST_FONTCONFIG_DLOPEN=on cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs --platform 26 build --lib --release)
./android/gradlew -p android :app:assembleRelease
"$ANDROID_HOME/platform-tools/adb" install -r android/app/build/outputs/apk/release/app-release.apk
```

The local release APK uses Android's debug signing key so it can be installed for testing. Do not distribute it as a production release; configure a private release key for that.

The APK includes only `arm64-v8a` native libraries. Use an ARM64 emulator image or ARM64 device; x86_64 emulators are not supported by this build. The Gradle message "Unable to strip ... libraries" is harmless when the build continues. `No connected devices` means start the emulator or connect and authorize a device, then rerun the install command.

Android uses a separate `mobile-rust` crate pinned to the GPUI Kit/mobile versions required by the experimental Android backend. The desktop app remains on GPUI Kit 0.12.0. Validate rendering and touch behavior on a device before relying on this mobile build.

## iOS

The iOS app reuses the mobile game UI and embeds it in a small UIKit host. A macOS machine with Xcode 15+ is required to build the app; Linux cannot run Xcode or the iOS Simulator.

On macOS, install XcodeGen and the Rust iOS device target, then build the unsigned app:

```bash
brew install xcodegen
rustup target add aarch64-apple-ios
(cd ios && xcodegen generate --spec project.yml)
xcodebuild -project ios/GuessGame.xcodeproj \
  -scheme GuessGame \
  -destination 'generic/platform=iOS' \
  CODE_SIGNING_ALLOWED=NO build
```

Linux can run the app's Rust tests and cross-check the iOS device Rust target, but cannot package or launch the `.app`:

```bash
rustup target add aarch64-apple-ios
cargo test --manifest-path mobile-rust/Cargo.toml
cargo check --manifest-path mobile-rust/Cargo.toml \
  --lib --target aarch64-apple-ios
```

CI cross-checks the iOS device Rust target, and GitHub Releases include an unsigned device `.ipa`. It needs Apple code signing before installation on an iPhone and cannot run in the Simulator. It is not a TestFlight archive.

## Testing

```bash
# Test the game and both interfaces
cargo test
```

## Project Structure

```
guess-game/
├── Cargo.toml
├── android/                 # Android Gradle APK host
├── mobile-rust/             # GPUI mobile native library
│   └── src/android_gui.rs   # Touch-first Android GPUI frontend
├── src/
│   ├── main.rs            # GUI binary entry point
│   ├── lib.rs             # Library root
│   ├── game.rs            # Game logic, modes, and unit tests
│   ├── gui.rs             # GPUI Kit frontend
│   └── cli.rs             # Ratatui frontend
└── target/
```

## Dependencies

- [`rand`](https://crates.io/crates/rand) - Random number generation
- [`clap`](https://crates.io/crates/clap) - Command-line argument parsing
- [`gpui-kit`](https://github.com/longbridge/gpui-kit) - Desktop GUI components and GPUI runtime
- [`ratatui`](https://crates.io/crates/ratatui) and [`crossterm`](https://crates.io/crates/crossterm) - Terminal CLI

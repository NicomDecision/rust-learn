# Guess the Number

A simple terminal number-guessing game written in Rust with Easy, Medium, and Hard modes.

![Guess the Number](assets/game.png)

## How to Play

1. Press any key on the splash screen to start.
2. Choose your difficulty with the arrow keys (or `j`/`k`) and `Enter`:
   - **Easy**: Guess 1 number (0-10)
   - **Medium**: Guess 5 numbers (0-10)
   - **Hard**: Guess 10 numbers (0-10)
3. Enter your guess (0-10) and press `Enter`.
4. The game tells you if a guess is wrong, already guessed, or how many numbers are left.
5. Guess all numbers to win! Press `Esc` at any time to quit.

Numbers are picked randomly at the start of each game, and every number in a game is unique.

You can also skip the difficulty menu by passing `--limit` (`-l`) with a number from `1` to `10`:

```bash
cargo run -- --limit 3
```

## Requirements

- Rust 1.85+ (2024 edition)

## Build & Run

```bash
# Build
cargo build --release

# Run
cargo run
```

Or run directly:
```bash
./target/release/hello_rust
```

## Testing

```bash
cargo test
```

## Project Structure

```
hello_rust/
├── Cargo.toml
├── src/
│   ├── main.rs            # CLI entry point
│   ├── lib.rs             # Library root
│   ├── game.rs            # Game logic, modes, and unit tests
│   └── ui.rs              # Terminal UI (ratatui)
└── target/
```

## Dependencies

- [`rand`](https://crates.io/crates/rand) - Random number generation
- [`clap`](https://crates.io/crates/clap) - Command-line argument parsing
- [`ratatui`](https://crates.io/crates/ratatui) - Terminal UI
- [`crossterm`](https://crates.io/crates/crossterm) - Terminal events and raw mode

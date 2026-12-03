# Guess the Number

One binary provides **two interfaces** for the number-guessing game:

- **Desktop GUI** built with GPUI Kit (default).
- **Terminal CLI** built with Ratatui.

Select the interface with `--interface gui` or `--interface cli`. Both share the same game logic and support Easy, Medium, and Hard modes.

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
cargo run -- --interface cli --limit 3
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
cargo run -- --interface cli
```

Or run directly:
```bash
./target/release/guess-game
```

## Testing

```bash
# Test the game and both interfaces
cargo test
```

## Project Structure

```
guess-game/
├── Cargo.toml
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

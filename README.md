# Guess the Number

A simple command-line number guessing game written in Rust.

## How to Play

1. The program generates a random number between 0 and 9
2. Enter your guess
3. The game tells you if your guess is too high, too low, or correct
4. Keep guessing until you get it right!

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

## Example

```
Guess the number!
5
Try higher
8
Try lower
7
You guessed it! 7
```

## Project Structure

```
hello_rust/
├── Cargo.toml
├── src/
│   └── main.rs
└── target/
```

## Dependencies

- [`rand`](https://crates.io/crates/rand) - Random number generation
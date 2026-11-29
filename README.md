# Guess the Number

A simple command-line number guessing game written in Rust with Easy, Medium and Hard modes.

## How to Play

1. Choose your difficulty with the arrow keys and Enter:
   - **Easy**: Guess 1 number (0-10)
   - **Medium**: Guess 5 numbers (0-10)
   - **Hard**: Guess 10 numbers (0-10)

2. Enter your guess for each number
3. The game tells you if a guess is wrong, or how many numbers are left
4. Guess all numbers to win!

Numbers are picked randomly at the start of each game, and every number in a game is unique.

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

## Example

```
Guess the number for 0 to 10! Choose you destiny!
Easy
Guess 1 number(s)
Enter number, please
5
Noooooo. Try again =) 
Enter number, please
7
You WIN!
```

## Project Structure

```
hello_rust/
├── Cargo.toml
├── src/
│   ├── main.rs            # Game loop
│   ├── helpers.rs         # Input, number generation, mode menu
│   └── tests/
│       └── helpers_test.rs
└── target/
```

## Dependencies

- [`rand`](https://crates.io/crates/rand) - Random number generation
- [`cli_select`](https://crates.io/crates/cli_select) - Terminal UI selection

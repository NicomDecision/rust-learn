use clap::Parser;
use hello_rust::game;
use hello_rust::ui;

use std::process;

#[derive(Parser)]
#[command(about = "A terminal number-guessing game")]
struct Args {
  /// Number of unique numbers to guess (1-10); skips difficulty menu
  #[arg(short, long, value_parser = clap::value_parser!(u8).range(1..=10))]
  limit: Option<u8>,
}

fn main() {
  let args = Args::parse();

  ui::say_hello();

  loop {
    let limit = match args.limit {
      Some(limit) => limit,
      None => match ui::mode_selector() {
        Ok(limit) => limit,
        Err(_) => {
          eprintln!("Wrong mode");
          process::exit(1);
        }
      },
    };

    game::play_game(limit);

    match ui::exit_game() {
      Ok("Yes") => continue,
      Ok("No") => break,
      _ => process::exit(1),
    }
  }
}

use clap::Parser;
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

  if let Err(e) = ui::run_app(args.limit) {
    eprintln!("Application error: {e}");
    process::exit(1);
  }
}

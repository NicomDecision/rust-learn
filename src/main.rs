use hello_rust::game;
use hello_rust::ui;

use std::process;

fn main() {
  ui::say_hello();

  loop {
    let limit = match ui::mode_selector() {
      Ok(limit) => limit,
      Err(_) => {
        eprintln!("Wrong mode");
        process::exit(1);
      }
    };

    game::play_game(limit);

    match ui::exit_game() {
      Ok("Yes") => continue,
      Ok("No") => break,
      _ => process::exit(1),
    }
  }
}

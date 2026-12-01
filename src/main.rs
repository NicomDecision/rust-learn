use hello_rust::ui;
use std::process;

fn main() {
  ui::say_hello();

  let mut correct = match ui::mode_selector() {
    Ok(c) => c,
    Err(_) => {
      eprintln!("Wrong mode");
      process::exit(1);
    }
  };

  loop {
    let Some(guess) = ui::get_input_number() else {
      break;
    };

    if correct.contains(&guess) {
      correct.retain(|&x| x != guess);
    } else {
      println!("Noooooo. Try again =) ");
      continue;
    }

    if correct.is_empty() {
      println!("You WIN!");
      break;
    } else {
      println!("{} number to guess left!", correct.len());
    }
  }

  process::exit(0);
}

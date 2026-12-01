use cli_select::Select;
use std::io::{self, BufRead, Error, ErrorKind};

use crate::game::MODES;

pub fn say_hello() {
  println!("Hello, welcome to the guessing game!");
  println!("Guess the number for 0 to 10!");
}

pub fn get_input_number() -> Option<u8> {
  get_input_number_from(&mut io::stdin().lock())
}

pub fn get_input_number_from(reader: &mut impl BufRead) -> Option<u8> {
  loop {
    println!("Enter number, please");
    let mut num = String::new();

    match reader.read_line(&mut num) {
      Ok(0) => return None,
      Ok(_) => {}
      Err(_) => {
        println!("Error reading input. Try again");
        continue;
      }
    }

    return match num.trim().parse() {
      Ok(n) => Some(n),
      Err(e) => {
        println!("Invalid input, please enter a number. {e}");
        continue;
      }
    };
  }
}

pub fn mode_selector() -> Result<u8, Error> {
  println!("Choose a difficulty:");
  let out = io::stdout();
  let names: Vec<&str> = MODES.iter().map(|m| m.name).collect();
  let mut select = Select::new(&names, out);
  let selected_item = select.start();

  match MODES.iter().find(|m| &m.name == selected_item) {
    Some(mode) => Ok(mode.limit),
    None => Err(Error::new(ErrorKind::InvalidData, "Invalid mode selected")),
  }
}

pub fn exit_game() -> Result<&'static str, Error> {
  println!("Do you want to play again?");
  let out = io::stdout();
  let answer = vec!["Yes", "No"];
  let mut select = Select::new(&answer, out);
  let selected_item = select.start();

  match answer.iter().find(|a| *a == selected_item) {
    Some(answer) => Ok(answer),
    None => Err(Error::new(
      ErrorKind::InvalidData,
      "Invalid answer selected",
    )),
  }
}

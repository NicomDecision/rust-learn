use cli_select::Select;
use rand::{self};
use std::io::{
  self, Error,
  ErrorKind::{self},
};

#[path = "./tests/helpers_test.rs"]
mod helpers_tests;

pub fn get_input_number() -> Option<u8> {
  loop {
    println!("Enter number, please");
    let mut num = String::new();

    match io::stdin().read_line(&mut num) {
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

pub fn gen_numbers(limit: u8) -> Vec<u8> {
  assert!(limit > 0 && limit <= 10);

  let mut numbers = Vec::new();
  for _ in 0..limit {
    loop {
      let num = rand::random_range(0..=10);

      if numbers.contains(&num) {
        continue;
      }

      numbers.push(num);
      break;
    }
  }

  numbers
}

pub fn sey_hello() {
  println!("Hello, welcome to the guessing game!");
  println!("Guess the number for 0 to 10!");
}

struct Mode {
  name: &'static str,
  limit: u8,
}

const MODES: [Mode; 3] = {
  [
    Mode {
      name: "Easy",
      limit: 1,
    },
    Mode {
      name: "Medium",
      limit: 5,
    },
    Mode {
      name: "Hard",
      limit: 10,
    },
  ]
};

pub fn mode_selector() -> Result<Vec<u8>, Error> {
  let out = io::stdout();
  let names: Vec<&str> = MODES.iter().map(|m| m.name).collect();
  let mut select = Select::new(&names, out);
  let selected_item = select.start();

  match MODES.iter().find(|m| &m.name == selected_item) {
    Some(mode) => Ok(gen_numbers(mode.limit)),
    None => Err(Error::new(ErrorKind::InvalidData, "Invalid mode selected")),
  }
}

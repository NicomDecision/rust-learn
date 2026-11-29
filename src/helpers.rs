use cli_select::Select;
use rand;
use std::io::{
    self, Error,
    ErrorKind::{self},
};

#[path = "./tests/helpers_test.rs"]
mod helpers_tests;

pub fn get_input_number() -> u8 {
    loop {
        println!("Enter number, please");
        let mut num = String::new();

        if io::stdin().read_line(&mut num).is_err() {
            println!("Error reading input. Try again");
            continue;
        }

        return match num.trim().parse() {
            Ok(n) => n,
            Err(e) => {
                println!("Invalid input, please enter a number. {e}");
                continue;
            }
        };
    }
}

pub fn gen_numbers(limit: u8) -> Vec<u8> {
    let mut correct = Vec::new();

    for _ in 0..limit {
        loop {
            let num = rand::random_range(0..=10);

            if correct.contains(&num) {
                continue;
            }

            correct.push(num);
            break;
        }
    }

    return correct;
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

    match selected_item {
        &"Easy" => Ok(gen_numbers(MODES[0].limit)),
        &"Medium" => Ok(gen_numbers(MODES[1].limit)),
        &"Hard" => Ok(gen_numbers(MODES[2].limit)),
        _ => Err(Error::new(ErrorKind::Other, "Invalid mode selected")),
    }
}

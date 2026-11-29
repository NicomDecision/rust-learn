use rand;
use std::{cmp::Ordering, io, process};

fn main() {
    println!("Guess the number!");
    let current = rand::random_range(0..10);

    loop {
        let guess = get_input_number();

        match guess.cmp(&current) {
            Ordering::Equal => {
                println!("You guessed it! {}", current);
                break;
            }
            Ordering::Greater => println!("Try lower"),
            Ordering::Less => println!("Try higher"),
        }
    }

    process::exit(0);
}

fn get_input_number() -> u32 {
    loop {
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

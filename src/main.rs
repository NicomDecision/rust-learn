mod helpers;

use std::process;

fn main() {
    helpers::sey_hello();

    let mut correct = match helpers::mode_selector() {
        Ok(c) => c,
        Err(_) => {
            eprintln!("Wrong mode");
            process::exit(1);
        }
    };

    loop {
        let guess = helpers::get_input_number();

        if correct.contains(&guess) {
            correct.retain(|&x| x != guess);
        } else {
            println!("Noooooo. Try again =) ");
            continue;
        }

        if correct.len() == 0 {
            println!("You WIN!");
            break;
        } else {
            println!("{} number to guess left!", correct.len());
        }
    }

    process::exit(0);
}

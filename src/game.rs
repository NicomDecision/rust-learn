use crate::ui;
use rand::seq::index;
use std::io::{self, BufRead};

pub struct Mode {
  pub name: &'static str,
  pub limit: u8,
}

pub const MODES: [Mode; 3] = [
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
];

pub fn gen_numbers(limit: u8) -> Vec<u8> {
  assert!(limit > 0 && limit <= 10);

  let mut rng = rand::rng();
  index::sample(&mut rng, 11, limit as usize)
    .into_iter()
    .map(|m| m as u8)
    .collect()
}

pub fn play_game(limit: u8) {
  play_game_with_input(limit, io::stdin().lock());
}

pub fn play_game_with_input(limit: u8, mut reader: impl BufRead) {
  let mut correct = gen_numbers(limit);

  loop {
    let Some(guess) = ui::get_input_number_from(&mut reader) else {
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
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_gen_numbers_1() {
    let result = gen_numbers(1);
    assert_eq!(result.len(), 1);
  }

  #[test]
  fn test_gen_numbers_10() {
    let result = gen_numbers(10);
    assert_eq!(result.len(), 10);
  }

  #[test]
  #[should_panic]
  fn test_gen_numbers_0_panics() {
    gen_numbers(0);
  }

  #[test]
  fn test_gen_numbers_values_are_unique_and_in_range() {
    for _ in 0..100 {
      let result = gen_numbers(10);
      let mut sorted = result.clone();
      sorted.sort();
      sorted.dedup();
      assert_eq!(sorted.len(), result.len());
      assert!(result.iter().all(|&n| n <= 10));
    }
  }

  #[test]
  #[should_panic]
  fn test_gen_numbers_above_10_panics() {
    gen_numbers(11);
  }

  #[test]
  fn test_play_game() {
    let fake_input = io::Cursor::new("0\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n");
    play_game_with_input(1, fake_input);
  }
}

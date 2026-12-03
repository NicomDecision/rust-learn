// use crate::ui;
use rand::seq::index;
// use std::io::{self, BufRead};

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

#[derive(Debug, PartialEq)]
pub enum GuessResult {
  OutOfRange,
  AlreadyGuessed,
  Correct { left: usize },
  Wrong,
  Won { attempts: usize },
}

pub struct GameState {
  pub remaining: Vec<u8>,
  pub guessed: Vec<u8>,
  pub attempts: usize,
}

impl GameState {
  pub fn new(limit: u8) -> Self {
    Self {
      remaining: gen_numbers(limit),
      guessed: Vec::new(),
      attempts: 0,
    }
  }

  pub fn guess(&mut self, n: u8) -> GuessResult {
    if n > 10 {
      return GuessResult::OutOfRange;
    }
    if self.guessed.contains(&n) {
      return GuessResult::AlreadyGuessed;
    }

    self.attempts += 1;
    self.guessed.push(n);

    if self.remaining.contains(&n) {
      self.remaining.retain(|&x| x != n);
      if self.remaining.is_empty() {
        GuessResult::Won {
          attempts: self.attempts,
        }
      } else {
        GuessResult::Correct {
          left: self.remaining.len(),
        }
      }
    } else {
      GuessResult::Wrong
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn state_with(remaining: Vec<u8>) -> GameState {
    GameState {
      remaining,
      guessed: Vec::new(),
      attempts: 0,
    }
  }

  #[test]
  fn guess_out_of_range_does_not_change_state() {
    let mut state = state_with(vec![1, 10]);

    assert_eq!(state.guess(11), GuessResult::OutOfRange);
    assert_eq!(state.remaining, vec![1, 10]);
    assert!(state.guessed.is_empty());
    assert_eq!(state.attempts, 0);
  }

  #[test]
  fn guess_already_guessed_does_not_change_attempt_count() {
    let mut state = state_with(vec![10]);
    state.guessed.push(10);

    assert_eq!(state.guess(10), GuessResult::AlreadyGuessed);
    assert_eq!(state.guessed, vec![10]);
    assert_eq!(state.attempts, 0);
  }

  #[test]
  fn guess_correct_reports_remaining_targets() {
    let mut state = state_with(vec![4, 10]);

    assert_eq!(state.guess(10), GuessResult::Correct { left: 1 });
    assert_eq!(state.remaining, vec![4]);
    assert_eq!(state.guessed, vec![10]);
    assert_eq!(state.attempts, 1);
  }

  #[test]
  fn guess_wrong_records_attempt() {
    let mut state = state_with(vec![4]);

    assert_eq!(state.guess(0), GuessResult::Wrong);
    assert_eq!(state.remaining, vec![4]);
    assert_eq!(state.guessed, vec![0]);
    assert_eq!(state.attempts, 1);
  }

  #[test]
  fn guess_won_reports_attempt_count_at_limit() {
    let mut state = state_with(vec![10]);

    assert_eq!(state.guess(10), GuessResult::Won { attempts: 1 });
    assert!(state.remaining.is_empty());
    assert_eq!(state.guessed, vec![10]);
    assert_eq!(state.attempts, 1);
  }

  #[test]
  fn guesses_accept_zero_and_ten_boundaries() {
    let mut state = state_with(vec![0, 10]);

    assert_eq!(state.guess(0), GuessResult::Correct { left: 1 });
    assert_eq!(state.guess(10), GuessResult::Won { attempts: 2 });
  }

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
}

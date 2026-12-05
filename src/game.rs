use rand::RngExt;

#[derive(Clone, Copy)]
pub enum Level {
  Easy,
  Medium,
  Hard,
}

impl Level {
  pub fn min(self) -> u8 {
    1
  }

  pub fn max(self) -> u8 {
    match self {
      Level::Easy => 10,
      Level::Medium => 50,
      Level::Hard => 100,
    }
  }
}

pub struct Mode {
  pub name: &'static str,
  pub level: Level,
}

pub const MODES: [Mode; 3] = [
  Mode {
    name: "Easy",
    level: Level::Easy,
  },
  Mode {
    name: "Medium",
    level: Level::Medium,
  },
  Mode {
    name: "Hard",
    level: Level::Hard,
  },
];

#[derive(Debug, PartialEq)]
pub enum GuessResult {
  OutOfRange,
  TooHigh,
  TooLow,
  Won { attempts: usize },
}

pub struct GameState {
  pub secret: u8,
  pub min: u8,
  pub max: u8,
  pub attempts: usize,
  pub guesses: Vec<u8>,
}

impl GameState {
  pub fn new(level: Level) -> Self {
    let min = level.min();
    let max = level.max();
    let secret = rand::rng().random_range(min..=max);
    Self {
      secret,
      min,
      max,
      attempts: 0,
      guesses: Vec::new(),
    }
  }

  pub fn guess(&mut self, n: u8) -> GuessResult {
    if n < self.min || n > self.max {
      return GuessResult::OutOfRange;
    }
    self.attempts += 1;
    self.guesses.push(n);
    if n == self.secret {
      GuessResult::Won {
        attempts: self.attempts,
      }
    } else if n > self.secret {
      GuessResult::TooHigh
    } else {
      GuessResult::TooLow
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn state_with(secret: u8, min: u8, max: u8) -> GameState {
    GameState {
      secret,
      min,
      max,
      attempts: 0,
      guesses: Vec::new(),
    }
  }

  #[test]
  fn guess_out_of_range_does_not_change_state() {
    let mut state = state_with(5, 1, 10);
    assert_eq!(state.guess(0), GuessResult::OutOfRange);
    assert_eq!(state.guess(11), GuessResult::OutOfRange);
    assert_eq!(state.attempts, 0);
    assert!(state.guesses.is_empty());
  }

  #[test]
  fn guess_too_high_records_attempt() {
    let mut state = state_with(5, 1, 10);
    assert_eq!(state.guess(8), GuessResult::TooHigh);
    assert_eq!(state.attempts, 1);
    assert_eq!(state.guesses, vec![8]);
  }

  #[test]
  fn guess_too_low_records_attempt() {
    let mut state = state_with(5, 1, 10);
    assert_eq!(state.guess(3), GuessResult::TooLow);
    assert_eq!(state.attempts, 1);
    assert_eq!(state.guesses, vec![3]);
  }

  #[test]
  fn guess_won_reports_attempt_count() {
    let mut state = state_with(5, 1, 10);
    assert_eq!(state.guess(5), GuessResult::Won { attempts: 1 });
    assert_eq!(state.attempts, 1);
  }

  #[test]
  fn secret_is_always_in_range() {
    for _ in 0..100 {
      let state = GameState::new(Level::Easy);
      assert!(state.secret >= state.min && state.secret <= state.max);
    }
    for _ in 0..100 {
      let state = GameState::new(Level::Hard);
      assert!(state.secret >= state.min && state.secret <= state.max);
    }
  }

  #[test]
  fn level_ranges_are_expected() {
    assert_eq!(Level::Easy.min(), 1);
    assert_eq!(Level::Easy.max(), 10);
    assert_eq!(Level::Medium.max(), 50);
    assert_eq!(Level::Hard.max(), 100);
  }
}

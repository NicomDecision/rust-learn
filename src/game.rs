use rand::RngExt;
use rand::seq::SliceRandom;
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub enum Level {
  Easy,
  Medium,
  Hard,
  Extreme,
}

impl Level {
  pub const ALL: [Level; 4] = [Level::Easy, Level::Medium, Level::Hard, Level::Extreme];

  pub fn min(self) -> u8 {
    1
  }

  pub fn max(self) -> u8 {
    match self {
      Level::Easy => 10,
      Level::Medium => 50,
      Level::Hard => 100,
      Level::Extreme => 250,
    }
  }

  // Wrong guesses allowed before the round is lost. None means unlimited.
  pub fn max_attempts(self) -> Option<usize> {
    match self {
      Level::Easy => None,
      Level::Medium => Some(10),
      Level::Hard => Some(10),
      Level::Extreme => Some(5),
    }
  }

  // Canonical English key used for persisted stats. Never localize this.
  pub fn stat_key(self) -> &'static str {
    match self {
      Level::Easy => "Easy",
      Level::Medium => "Medium",
      Level::Hard => "Hard",
      Level::Extreme => "Extreme",
    }
  }

  pub fn label(self) -> String {
    match self {
      Level::Easy => t!("level.easy").to_string(),
      Level::Medium => t!("level.medium").to_string(),
      Level::Hard => t!("level.hard").to_string(),
      Level::Extreme => t!("level.extreme").to_string(),
    }
  }

  pub fn difficulty_meta(self) -> String {
    match self {
      Level::Easy => t!("level.easy_meta").to_string(),
      Level::Medium => t!("level.medium_meta").to_string(),
      Level::Hard => t!("level.hard_meta").to_string(),
      Level::Extreme => t!("level.extreme_meta").to_string(),
    }
  }

  pub fn pill_label(self) -> String {
    match self {
      Level::Easy => t!("level.easy_pill").to_string(),
      Level::Medium => t!("level.medium_pill").to_string(),
      Level::Hard => t!("level.hard_pill").to_string(),
      Level::Extreme => t!("level.extreme_pill").to_string(),
    }
  }
}

pub struct Mode {
  pub name: &'static str,
  pub level: Level,
}

pub const MODES: [Mode; 4] = [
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
  Mode {
    name: "Extreme",
    level: Level::Extreme,
  },
];

#[derive(Debug, PartialEq)]
pub enum GuessResult {
  OutOfRange,
  TooHigh,
  TooLow,
  Won { attempts: usize },
  Lost { secret: u8, attempts: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proximity {
  Ready,
  Cold,
  Warm,
  Hot,
  Win,
}

impl Proximity {
  pub fn label(self) -> String {
    match self {
      Proximity::Ready => t!("proximity.ready").to_string(),
      Proximity::Cold => t!("proximity.cold").to_string(),
      Proximity::Warm => t!("proximity.warm").to_string(),
      Proximity::Hot => t!("proximity.hot").to_string(),
      Proximity::Win => t!("proximity.win").to_string(),
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessDirection {
  Low,
  High,
  Win,
}

#[derive(Clone)]
pub struct GameState {
  pub secret: u8,
  pub min: u8,
  pub max: u8,
  pub min_bound: u8,
  pub max_bound: u8,
  pub attempts: usize,
  pub guesses: Vec<u8>,
  pub max_attempts: Option<usize>,
  pub hint_used: bool,
  pub hint_text: Option<String>,
  buttons: Vec<u8>,
}

impl GameState {
  pub fn new(level: Level) -> Self {
    Self::new_custom(level.min(), level.max(), level.max_attempts())
  }

  pub fn new_custom(min: u8, max: u8, max_attempts: Option<usize>) -> Self {
    let min = min.max(1);
    let max = max.max(min.saturating_add(1)).min(250);
    let max_attempts = max_attempts.map(|a| a.max(1));
    let secret = rand::rng().random_range(min..=max);
    let mut state = Self {
      secret,
      min,
      max,
      min_bound: min,
      max_bound: max,
      attempts: 0,
      guesses: Vec::new(),
      max_attempts,
      hint_used: false,
      hint_text: None,
      buttons: Vec::new(),
    };
    state.buttons = state.build_buttons();
    state
  }

  // Fresh game with the same bounds and attempt limit (used for replay).
  pub fn restart(&self) -> Self {
    Self::new_custom(self.min, self.max, self.max_attempts)
  }

  pub fn use_hint(&mut self) -> Option<&str> {
    if self.hint_used {
      return None;
    }
    self.hint_used = true;
    let parity = if self.secret.is_multiple_of(2) {
      t!("hint.even").to_string()
    } else {
      t!("hint.odd").to_string()
    };
    self.hint_text = Some(t!("hint.text", parity = parity).to_string());
    self.hint_text.as_deref()
  }

  // Hard (max > 50) offers 20 choices per turn, other wide levels 10.
  fn button_count(&self) -> usize {
    if self.max.saturating_sub(self.min) >= 50 {
      20
    } else {
      10
    }
  }

  // Buttons the player may pick this turn. Small ranges (<= 10) show all
  // numbers; wider levels show a random subset with the secret always included.
  fn build_buttons(&self) -> Vec<u8> {
    if self.max.saturating_sub(self.min) < 10 {
      return (self.min..=self.max).collect();
    }
    let count = self.button_count();
    let mut candidates: Vec<u8> = (self.min..=self.max)
      .filter(|n| *n != self.secret && !self.guesses.contains(n))
      .collect();
    candidates.shuffle(&mut rand::rng());
    let mut buttons = Vec::with_capacity(count);
    buttons.push(self.secret);
    buttons.extend(candidates.into_iter().take(count - 1));
    buttons.sort_unstable();
    buttons
  }

  pub fn current_buttons(&self) -> &[u8] {
    &self.buttons
  }

  pub fn guess(&mut self, n: u8) -> GuessResult {
    if n < self.min || n > self.max {
      return GuessResult::OutOfRange;
    }
    if self.guesses.contains(&n) {
      return if n == self.secret {
        GuessResult::Won {
          attempts: self.attempts,
        }
      } else if n > self.secret {
        GuessResult::TooHigh
      } else {
        GuessResult::TooLow
      };
    }
    self.attempts += 1;
    self.guesses.insert(0, n);
    if n == self.secret {
      self.min_bound = n;
      self.max_bound = n;
      GuessResult::Won {
        attempts: self.attempts,
      }
    } else {
      if n < self.secret {
        self.min_bound = self.min_bound.max(n.saturating_add(1));
      } else {
        self.max_bound = self.max_bound.min(n.saturating_sub(1));
      }
      self.buttons = self.build_buttons();
      if self
        .max_attempts
        .is_some_and(|limit| self.attempts >= limit)
      {
        GuessResult::Lost {
          secret: self.secret,
          attempts: self.attempts,
        }
      } else if n > self.secret {
        GuessResult::TooHigh
      } else {
        GuessResult::TooLow
      }
    }
  }

  pub fn won(&self) -> bool {
    self.guesses.first() == Some(&self.secret)
  }

  pub fn lost(&self) -> bool {
    !self.won()
      && self
        .max_attempts
        .is_some_and(|limit| self.attempts >= limit)
  }

  pub fn proximity(&self) -> Proximity {
    let Some(&last) = self.guesses.first() else {
      return Proximity::Ready;
    };
    let diff = self.secret.abs_diff(last);
    if diff == 0 {
      return Proximity::Win;
    }
    let ratio = f32::from(diff) / f32::from(self.max.max(1));
    if diff <= 2 || ratio <= 0.05 {
      Proximity::Hot
    } else if ratio <= 0.18 {
      Proximity::Warm
    } else {
      Proximity::Cold
    }
  }

  pub fn last_direction(&self) -> Option<GuessDirection> {
    self.guesses.first().map(|&n| self.direction_of(n))
  }

  pub fn direction_of(&self, guess: u8) -> GuessDirection {
    if guess == self.secret {
      GuessDirection::Win
    } else if guess < self.secret {
      GuessDirection::Low
    } else {
      GuessDirection::High
    }
  }

  pub fn narrowed_pct(&self) -> u8 {
    if self.won() {
      return 100;
    }
    let total = f32::from(self.max.max(1));
    let remaining = f32::from(
      self
        .max_bound
        .saturating_sub(self.min_bound)
        .saturating_add(1),
    )
    .max(1.0);
    (((total - remaining) / total) * 100.0)
      .round()
      .clamp(0.0, 100.0) as u8
  }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LevelStats {
  pub games_played: u32,
  pub games_won: u32,
  pub best_attempts: Option<usize>,
}

impl LevelStats {
  pub fn win_rate_pct(&self) -> u32 {
    (self.games_won * 100)
      .checked_div(self.games_played)
      .unwrap_or(0)
  }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlayerStats {
  pub current_streak: u32,
  pub best_streak: u32,
  pub by_level: HashMap<String, LevelStats>,
}

impl PlayerStats {
  pub fn record_win(&mut self, level_key: &str, attempts: usize) {
    self.current_streak += 1;
    self.best_streak = self.best_streak.max(self.current_streak);
    let entry = self.by_level.entry(level_key.to_string()).or_default();
    entry.games_played += 1;
    entry.games_won += 1;
    entry.best_attempts = Some(match entry.best_attempts {
      Some(best) => best.min(attempts),
      None => attempts,
    });
  }

  pub fn record_loss(&mut self, level_key: &str) {
    self.current_streak = 0;
    let entry = self.by_level.entry(level_key.to_string()).or_default();
    entry.games_played += 1;
  }

  pub fn load(path: &Path) -> Self {
    std::fs::read_to_string(path)
      .ok()
      .and_then(|s| serde_json::from_str(&s).ok())
      .unwrap_or_default()
  }

  pub fn save(&self, path: &Path) {
    if let Some(parent) = path.parent() {
      let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(self) {
      let _ = std::fs::write(path, json);
    }
  }
}

pub fn default_stats_path() -> Option<PathBuf> {
  if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
    return Some(PathBuf::from(xdg).join("guess-game").join("stats.json"));
  }
  std::env::var("HOME")
    .ok()
    .map(|h| PathBuf::from(h).join(".guess-game").join("stats.json"))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn state_with(secret: u8, min: u8, max: u8) -> GameState {
    let mut state = GameState {
      secret,
      min,
      max,
      min_bound: min,
      max_bound: max,
      attempts: 0,
      guesses: Vec::new(),
      max_attempts: None,
      hint_used: false,
      hint_text: None,
      buttons: Vec::new(),
    };
    state.buttons = state.build_buttons();
    state
  }

  fn limited_state(secret: u8, min: u8, max: u8, limit: usize) -> GameState {
    let mut state = state_with(secret, min, max);
    state.max_attempts = Some(limit);
    state
  }

  #[test]
  fn max_attempts_per_level() {
    assert_eq!(Level::Easy.max_attempts(), None);
    assert_eq!(Level::Medium.max_attempts(), Some(10));
    assert_eq!(Level::Hard.max_attempts(), Some(10));
    assert_eq!(Level::Extreme.max_attempts(), Some(5));
  }

  #[test]
  fn restart_keeps_custom_bounds_and_attempts() {
    let mut state = limited_state(50, 20, 80, 3);
    state.guess(40);
    state.guess(50);
    let fresh = state.restart();
    assert_eq!((fresh.min, fresh.max), (20, 80));
    assert_eq!(fresh.max_attempts, Some(3));
    assert!(fresh.attempts == 0 && fresh.guesses.is_empty());
    assert!((20..=80).contains(&fresh.secret));
  }

  #[test]
  fn lost_on_final_wrong_guess() {
    let mut state = limited_state(50, 1, 100, 2);
    assert_eq!(state.guess(10), GuessResult::TooLow);
    assert!(!state.lost());
    assert_eq!(
      state.guess(90),
      GuessResult::Lost {
        secret: 50,
        attempts: 2
      }
    );
    assert!(state.lost());
    assert!(!state.won());
  }

  #[test]
  fn won_on_final_try_is_a_win() {
    let mut state = limited_state(50, 1, 100, 2);
    assert_eq!(state.guess(10), GuessResult::TooLow);
    assert_eq!(state.guess(50), GuessResult::Won { attempts: 2 });
    assert!(state.won());
    assert!(!state.lost());
  }

  #[test]
  fn unlimited_level_never_loses() {
    let mut state = state_with(50, 1, 100);
    for n in 1..=100u8 {
      let result = state.guess(n);
      assert!(!matches!(result, GuessResult::Lost { .. }));
    }
    assert!(!state.lost());
  }

  #[test]
  fn duplicate_guess_does_not_consume_try() {
    let mut state = limited_state(50, 1, 100, 2);
    state.guess(10);
    state.guess(10);
    assert_eq!(state.attempts, 1);
    assert!(!state.lost());
  }

  #[test]
  fn new_state_carries_level_limit() {
    assert_eq!(GameState::new(Level::Medium).max_attempts, Some(10));
    assert_eq!(GameState::new(Level::Hard).max_attempts, Some(10));
    assert_eq!(GameState::new(Level::Extreme).max_attempts, Some(5));
    assert_eq!(GameState::new(Level::Easy).max_attempts, None);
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
  fn guesses_are_newest_first() {
    let mut state = state_with(10, 1, 20);
    state.guess(3);
    state.guess(5);
    assert_eq!(state.guesses, vec![5, 3]);
  }

  #[test]
  fn guess_won_reports_attempt_count() {
    let mut state = state_with(5, 1, 10);
    assert_eq!(state.guess(5), GuessResult::Won { attempts: 1 });
    assert_eq!(state.attempts, 1);
  }

  #[test]
  fn duplicate_guess_does_not_count_twice() {
    let mut state = state_with(5, 1, 10);
    assert_eq!(state.guess(8), GuessResult::TooHigh);
    assert_eq!(state.guess(8), GuessResult::TooHigh);
    assert_eq!(state.attempts, 1);
    assert_eq!(state.guesses, vec![8]);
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

  #[test]
  fn easy_buttons_are_fixed_one_to_ten() {
    let state = state_with(5, 1, 10);
    assert_eq!(state.current_buttons(), (1..=10).collect::<Vec<_>>());
  }

  #[test]
  fn wide_buttons_are_ten_unique_in_range_with_secret() {
    for hit in [Level::Medium, Level::Hard] {
      let mut state = GameState::new(hit);
      for _ in 0..50 {
        let buttons = state.current_buttons();
        let expected = if matches!(hit, Level::Hard) { 20 } else { 10 };
        assert_eq!(buttons.len(), expected);
        let mut sorted = buttons.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), expected);
        assert!(buttons.contains(&state.secret));
        assert!(buttons.iter().all(|n| *n >= state.min && *n <= state.max));
        let _ = state.guess(state.secret);
      }
    }
  }

  #[test]
  fn wide_buttons_exclude_guessed_numbers() {
    let mut state = state_with(25, 1, 50);
    let victim = *state
      .current_buttons()
      .iter()
      .find(|n| **n != state.secret)
      .unwrap();
    state.guess(victim);
    assert!(!state.current_buttons().contains(&victim));
  }

  #[test]
  fn easy_buttons_stay_fixed_after_guesses() {
    let mut state = state_with(5, 1, 10);
    state.guess(3);
    state.guess(7);
    assert_eq!(state.current_buttons(), (1..=10).collect::<Vec<_>>());
  }

  #[test]
  fn wide_buttons_stay_valid_after_many_wrong_guesses() {
    let mut state = state_with(50, 1, 100);
    for n in 1..=40u8 {
      state.guess(n);
    }
    let buttons = state.current_buttons();
    assert_eq!(buttons.len(), 20);
    assert!(buttons.contains(&state.secret));
    for n in &state.guesses {
      assert!(!buttons.contains(n), "{n} must not be offered again");
    }
    let mut sorted = buttons.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), buttons.len());
  }

  #[test]
  fn buttons_shrink_when_few_candidates_remain() {
    let mut state = state_with(20, 1, 20);
    for n in 1..=15u8 {
      state.guess(n);
    }
    assert_eq!(state.current_buttons(), vec![16, 17, 18, 19, 20]);
  }

  #[test]
  fn bounds_and_proximity_update_on_guesses() {
    let mut state = state_with(50, 1, 100);
    assert_eq!(state.proximity(), Proximity::Ready);
    assert_eq!((state.min_bound, state.max_bound), (1, 100));
    assert_eq!(state.narrowed_pct(), 0);

    state.guess(20);
    assert_eq!((state.min_bound, state.max_bound), (21, 100));
    assert_eq!(state.proximity(), Proximity::Cold);
    assert_eq!(state.last_direction(), Some(GuessDirection::Low));

    state.guess(60);
    assert_eq!((state.min_bound, state.max_bound), (21, 59));
    assert_eq!(state.proximity(), Proximity::Warm);
    assert_eq!(state.last_direction(), Some(GuessDirection::High));

    state.guess(49);
    assert_eq!((state.min_bound, state.max_bound), (50, 59));
    assert_eq!(state.proximity(), Proximity::Hot);

    state.guess(50);
    assert!(state.won());
    assert_eq!((state.min_bound, state.max_bound), (50, 50));
    assert_eq!(state.proximity(), Proximity::Win);
    assert_eq!(state.narrowed_pct(), 100);
  }

  #[test]
  fn custom_mode_clamps_and_plays() {
    let state = GameState::new_custom(50, 40, Some(0));
    assert_eq!(state.min, 50);
    assert_eq!(state.max, 51);
    assert_eq!(state.max_attempts, Some(1));
    assert!(state.secret >= 50 && state.secret <= 51);
  }

  #[test]
  fn hint_is_free_and_single_use() {
    let mut state = GameState::new(Level::Easy);
    state.secret = 4;
    assert!(!state.hint_used);
    let hint = state.use_hint().unwrap().to_string();
    assert!(hint.contains("EVEN") || hint.contains("парне"));
    assert!(state.hint_used);
    assert_eq!(state.attempts, 0);
    assert_eq!(state.use_hint(), None);
  }

  #[test]
  fn stats_track_streaks_and_roundtrip() {
    let mut stats = PlayerStats::default();
    stats.record_win("Easy", 3);
    stats.record_win("Easy", 2);
    assert_eq!(stats.current_streak, 2);
    assert_eq!(stats.best_streak, 2);
    assert_eq!(stats.by_level["Easy"].best_attempts, Some(2));
    stats.record_loss("Easy");
    assert_eq!(stats.current_streak, 0);
    assert_eq!(stats.best_streak, 2);
    assert_eq!(stats.by_level["Easy"].win_rate_pct(), 66);

    let tmp = std::env::temp_dir().join("guess_game_test_stats.json");
    stats.save(&tmp);
    let loaded = PlayerStats::load(&tmp);
    assert_eq!(stats, loaded);
    let _ = std::fs::remove_file(tmp);
  }
}

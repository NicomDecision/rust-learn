use crate::game::{GameState, GuessResult, Level, MODES};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
  Frame,
  layout::{Alignment, Constraint, Layout, Rect},
  style::{Color, Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};
use std::time::Duration;

const TITLE_ART: &str = include_str!("splash_title.txt");

enum Screen {
  Splash {
    selected: usize,
  },
  Playing {
    level: Level,
    state: GameState,
    input: String,
    message: String,
  },
  Won {
    attempts: usize,
  },
  Lost {
    level: Level,
    secret: u8,
    attempts: usize,
  },
}

pub fn run(initial_level: Option<Level>) -> std::io::Result<()> {
  let mut terminal = ratatui::init();
  let mut screen = match initial_level {
    Some(level) => Screen::Playing {
      level,
      state: GameState::new(level),
      input: String::new(),
      message: "Guess a number!".into(),
    },
    None => Screen::Splash { selected: 0 },
  };
  let mut tick = 0u64;
  let mut confirm_quit = false;

  loop {
    terminal.draw(|frame| draw(frame, &screen, tick, confirm_quit))?;
    if event::poll(Duration::from_millis(80))?
      && let Event::Key(key) = event::read()?
      && key.kind == KeyEventKind::Press
    {
      if confirm_quit {
        match key.code {
          KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => break,
          _ => confirm_quit = false,
        }
      } else if key.code == KeyCode::Esc {
        confirm_quit = true;
      } else if handle_key(&mut screen, key.code) {
        break;
      }
    }
    tick = tick.wrapping_add(1);
  }

  ratatui::restore();
  Ok(())
}

fn draw(frame: &mut Frame, screen: &Screen, tick: u64, confirm_quit: bool) {
  let area = frame.area();
  match screen {
    Screen::Splash { selected } => {
      let title_lines: Vec<Line> = TITLE_ART
        .lines()
        .map(|row| {
          let spans = row
            .chars()
            .enumerate()
            .map(|(col, ch)| {
              let wave = ((col as u64 + tick) % 24) as i16;
              let b = if wave < 12 {
                70 + wave * 15
              } else {
                250 - (wave - 12) * 15
              } as u8;
              Span::styled(ch.to_string(), Style::default().fg(Color::Rgb(b, b, 255)))
            })
            .collect::<Vec<_>>();
          Line::from(spans)
        })
        .collect();

      let width = TITLE_ART
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0) as u16;
      let title_height = title_lines.len() as u16;
      let chunks = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(title_height),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(MODES.len() as u16),
        Constraint::Fill(1),
      ])
      .split(area);
      let title_columns = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(width),
        Constraint::Fill(1),
      ])
      .split(chunks[1]);
      frame.render_widget(Paragraph::new(title_lines), title_columns[1]);
      frame.render_widget(
        Paragraph::new(Span::styled(
          "═══  D I F F I C U L T Y  ═══",
          Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Center),
        chunks[3],
      );
      let menu_columns = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(12),
        Constraint::Fill(1),
      ])
      .split(chunks[5]);
      let items = MODES
        .iter()
        .map(|mode| {
          let style = if matches!(mode.level, Level::Extreme) {
            Style::default().fg(Color::Red)
          } else {
            Style::default()
          };
          ListItem::new(mode.name).style(style)
        })
        .collect::<Vec<_>>();
      let mut state = ListState::default().with_selected(Some(*selected));
      frame.render_stateful_widget(
        List::new(items)
          .highlight_symbol("▶ ")
          .highlight_style(Style::default().add_modifier(Modifier::BOLD)),
        menu_columns[1],
        &mut state,
      );
    }
    Screen::Playing {
      state,
      input,
      message,
      ..
    } => {
      let limit = match state.max_attempts {
        Some(m) => m.to_string(),
        None => "∞".to_string(),
      };
      let text = format!(
        "{message}\n\nRange: {}-{}\nAttempts: {} / {limit}\nGuessed: {:?}\n\nYour guess: {input}_",
        state.min, state.max, state.attempts, state.guesses
      );
      frame.render_widget(
        Paragraph::new(text).block(
          Block::default()
            .title("Guessing Game (Esc to quit)")
            .borders(Borders::ALL),
        ),
        area,
      );
    }
    Screen::Won { attempts } => {
      frame.render_widget(
        Paragraph::new(format!(
          "You WIN in {attempts} attempts!\n\nPlay again? (y / n)"
        ))
        .block(Block::default().title("Victory!").borders(Borders::ALL)),
        area,
      );
    }
    Screen::Lost {
      secret, attempts, ..
    } => {
      frame.render_widget(
        Paragraph::new(format!(
          "The number was {secret}\nYou used {attempts} tries.\n\nPlay again? (y = restart / n = menu)"
        ))
        .block(Block::default().title("OUT OF TRIES").borders(Borders::ALL)),
        area,
      );
    }
  }
  if confirm_quit {
    draw_confirm(frame, area);
  }
}

fn draw_confirm(frame: &mut Frame, area: Rect) {
  let width = 34.min(area.width);
  let height = 5.min(area.height);
  let popup = Rect {
    x: area.x + (area.width - width) / 2,
    y: area.y + (area.height - height) / 2,
    width,
    height,
  };
  frame.render_widget(Clear, popup);
  frame.render_widget(
    Paragraph::new("Quit the game?\n\n   Y = quit    N = cancel")
      .alignment(Alignment::Center)
      .block(Block::default().title("Confirm").borders(Borders::ALL)),
    popup,
  );
}

fn handle_key(screen: &mut Screen, code: KeyCode) -> bool {
  let mut next_screen = None;
  match screen {
    Screen::Splash { selected } => match code {
      KeyCode::Up | KeyCode::Char('k') => *selected = selected.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') => *selected = (*selected + 1).min(MODES.len() - 1),
      KeyCode::Enter => {
        let level = MODES[*selected].level;
        next_screen = Some(Screen::Playing {
          level,
          state: GameState::new(level),
          input: String::new(),
          message: "Guess a number!".into(),
        });
      }
      _ => {}
    },
    Screen::Playing {
      level,
      state,
      input,
      message,
    } => {
      let level = *level;
      let finished = state.won() || state.lost();
      match code {
        _ if finished => {}
        KeyCode::Char(ch) if ch.is_ascii_digit() => input.push(ch),
        KeyCode::Backspace => {
          input.pop();
        }
        KeyCode::Enter => {
          match input.trim().parse::<u8>() {
            Ok(n) if state.guesses.contains(&n) => *message = format!("Already guessed {n}!"),
            Ok(n) => match state.guess(n) {
              GuessResult::OutOfRange => *message = "Enter a number in range!".into(),
              GuessResult::TooHigh => *message = "Too high!".into(),
              GuessResult::TooLow => *message = "Too low!".into(),
              GuessResult::Won { attempts } => next_screen = Some(Screen::Won { attempts }),
              GuessResult::Lost { secret, attempts } => {
                next_screen = Some(Screen::Lost {
                  level,
                  secret,
                  attempts,
                })
              }
            },
            Err(_) => *message = "Enter a number.".into(),
          }
          input.clear();
        }
        _ => {}
      }
    }
    Screen::Won { .. } => match code {
      KeyCode::Char('y') | KeyCode::Enter => {
        *screen = Screen::Splash { selected: 0 };
      }
      KeyCode::Char('n') => return true,
      _ => {}
    },
    Screen::Lost { level, .. } => match code {
      KeyCode::Char('y') | KeyCode::Enter => {
        let level = *level;
        next_screen = Some(Screen::Playing {
          level,
          state: GameState::new(level),
          input: String::new(),
          message: "Guess a number!".into(),
        });
      }
      KeyCode::Char('n') => next_screen = Some(Screen::Splash { selected: 0 }),
      _ => {}
    },
  }
  if let Some(next) = next_screen {
    *screen = next;
  }
  false
}

#[cfg(test)]
mod tests {
  use super::*;

  fn playing(level: Level) -> Screen {
    Screen::Playing {
      level,
      state: GameState::new(level),
      input: String::new(),
      message: String::new(),
    }
  }

  #[test]
  fn typed_guess_outside_choices_is_accepted() {
    let mut screen = playing(Level::Medium);
    let secret = match &screen {
      Screen::Playing { state, .. } => state.secret,
      _ => unreachable!(),
    };
    let guess = if secret == 1 { 2 } else { 1 };
    for ch in guess.to_string().chars() {
      handle_key(&mut screen, KeyCode::Char(ch));
    }
    handle_key(&mut screen, KeyCode::Enter);

    match &screen {
      Screen::Playing { state, message, .. } => {
        assert_eq!(state.attempts, 1);
        assert!(
          message.as_str() == "Too high!" || message.as_str() == "Too low!",
          "{message}"
        );
      }
      _ => panic!("game should still be in progress"),
    }
  }

  #[test]
  fn out_of_range_input_is_rejected() {
    let mut screen = playing(Level::Medium);
    for ch in "100".chars() {
      handle_key(&mut screen, KeyCode::Char(ch));
    }
    handle_key(&mut screen, KeyCode::Enter);

    match &screen {
      Screen::Playing { state, message, .. } => {
        assert_eq!(state.attempts, 0);
        assert_eq!(message.as_str(), "Enter a number in range!");
      }
      _ => panic!("game should still be in progress"),
    }
  }

  #[test]
  fn non_numeric_input_is_rejected() {
    let mut screen = playing(Level::Easy);
    handle_key(&mut screen, KeyCode::Char('x'));
    handle_key(&mut screen, KeyCode::Enter);

    match &screen {
      Screen::Playing { state, message, .. } => {
        assert_eq!(state.attempts, 0);
        assert_eq!(message.as_str(), "Enter a number.");
      }
      _ => panic!("game should still be in progress"),
    }
  }

  #[test]
  fn repeated_guess_shows_already_guessed() {
    let mut screen = playing(Level::Easy);
    let secret = match &screen {
      Screen::Playing { state, .. } => state.secret,
      _ => unreachable!(),
    };
    let n = if secret == 1 { 2 } else { 1 };
    for _ in 0..2 {
      for ch in n.to_string().chars() {
        handle_key(&mut screen, KeyCode::Char(ch));
      }
      handle_key(&mut screen, KeyCode::Enter);
    }

    match &screen {
      Screen::Playing { state, message, .. } => {
        assert_eq!(state.attempts, 1);
        assert_eq!(message.as_str(), format!("Already guessed {n}!").as_str());
      }
      _ => panic!("game should still be in progress"),
    }
  }

  fn type_and_enter(screen: &mut Screen, n: u8) {
    for ch in n.to_string().chars() {
      handle_key(screen, KeyCode::Char(ch));
    }
    handle_key(screen, KeyCode::Enter);
  }

  // Guess distinct wrong numbers until the Medium limit of 7 is reached.
  fn exhaust_medium() -> Screen {
    let mut screen = playing(Level::Medium);
    let secret = match &screen {
      Screen::Playing { state, .. } => state.secret,
      _ => unreachable!(),
    };
    let wrong = (1..=50u8).filter(|n| *n != secret).take(10);
    for n in wrong {
      type_and_enter(&mut screen, n);
    }
    screen
  }

  #[test]
  fn exhausting_attempts_enters_lost_screen() {
    let screen = exhaust_medium();
    match screen {
      Screen::Lost {
        level,
        secret,
        attempts,
      } => {
        assert!(matches!(level, Level::Medium));
        assert_eq!(attempts, 10);
        assert!((1..=50).contains(&secret));
      }
      _ => panic!("game should be lost after 7 wrong guesses"),
    }
  }

  #[test]
  fn lost_y_restarts_same_level() {
    let mut screen = exhaust_medium();
    handle_key(&mut screen, KeyCode::Char('y'));
    match screen {
      Screen::Playing { level, state, .. } => {
        assert!(matches!(level, Level::Medium));
        assert_eq!(state.attempts, 0);
      }
      _ => panic!("y should restart the game"),
    }
  }

  #[test]
  fn lost_n_returns_to_menu() {
    let mut screen = exhaust_medium();
    handle_key(&mut screen, KeyCode::Char('n'));
    assert!(matches!(screen, Screen::Splash { selected: 0 }));
  }
}

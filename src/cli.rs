use crate::game::{GameState, GuessResult, Level, MODES};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
  Frame,
  layout::{Alignment, Constraint, Layout},
  style::{Color, Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};
use std::time::Duration;

const TITLE_ART: &str = include_str!("splash_title.txt");

enum Screen {
  Splash {
    selected: usize,
  },
  Playing {
    state: GameState,
    current: u8,
    message: String,
  },
  Won {
    attempts: usize,
  },
}

pub fn run(initial_level: Option<Level>) -> std::io::Result<()> {
  let mut terminal = ratatui::init();
  let mut screen = match initial_level {
    Some(level) => Screen::Playing {
      state: GameState::new(level),
      current: level.min(),
      message: "Guess a number!".into(),
    },
    None => Screen::Splash { selected: 0 },
  };
  let mut tick = 0u64;

  loop {
    terminal.draw(|frame| draw(frame, &screen, tick))?;
    if event::poll(Duration::from_millis(80))?
      && let Event::Key(key) = event::read()?
      && key.kind == KeyEventKind::Press
      && handle_key(&mut screen, key.code)
    {
      break;
    }
    tick = tick.wrapping_add(1);
  }

  ratatui::restore();
  Ok(())
}

fn draw(frame: &mut Frame, screen: &Screen, tick: u64) {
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
        .map(|mode| ListItem::new(mode.name))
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
      current,
      message,
    } => {
      let text = format!(
        "{message}\n\nAttempts: {}\nGuessed: {:?}\n\nYour guess: {current}  (←/→ ±1, ↑/↓ ±10, Enter)",
        state.attempts, state.guesses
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
  }
}

fn handle_key(screen: &mut Screen, code: KeyCode) -> bool {
  if code == KeyCode::Esc {
    return true;
  }

  let mut next_screen = None;
  match screen {
    Screen::Splash { selected } => match code {
      KeyCode::Up | KeyCode::Char('k') => *selected = selected.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') => *selected = (*selected + 1).min(MODES.len() - 1),
      KeyCode::Enter => {
        let level = MODES[*selected].level;
        next_screen = Some(Screen::Playing {
          state: GameState::new(level),
          current: level.min(),
          message: "Guess a number!".into(),
        });
      }
      _ => {}
    },
    Screen::Playing {
      state,
      current,
      message,
    } => match code {
      KeyCode::Left | KeyCode::Char('h') => *current = current.saturating_sub(1).max(state.min),
      KeyCode::Right | KeyCode::Char('l') => *current = (*current + 1).min(state.max),
      KeyCode::Up | KeyCode::Char('k') => *current = (*current + 10).min(state.max),
      KeyCode::Down | KeyCode::Char('j') => *current = current.saturating_sub(10).max(state.min),
      KeyCode::Enter => match state.guess(*current) {
        GuessResult::OutOfRange => *message = "Enter a number in range!".into(),
        GuessResult::TooHigh => *message = "Too high!".into(),
        GuessResult::TooLow => *message = "Too low!".into(),
        GuessResult::Won { attempts } => next_screen = Some(Screen::Won { attempts }),
      },
      _ => {}
    },
    Screen::Won { .. } => match code {
      KeyCode::Char('y') | KeyCode::Enter => {
        *screen = Screen::Splash { selected: 0 };
      }
      KeyCode::Char('n') => return true,
      _ => {}
    },
  }
  if let Some(next) = next_screen {
    *screen = next;
  }
  false
}

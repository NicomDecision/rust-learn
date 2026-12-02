use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
  Frame,
  layout::{Alignment, Constraint, Layout},
  style::{Color, Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};
use std::time::Duration;

use crate::game::{GameState, GuessResult, MODES};
const TITLE_ART: &str = include_str!("splash_title.txt");

enum Screen {
  Splash {
    selected: usize,
  },
  Playing {
    state: GameState,
    input: String,
    message: String,
  },
  Won {
    attempts: usize,
  },
}

pub fn run_app(initial_limit: Option<u8>) -> std::io::Result<()> {
  let mut terminal = ratatui::init();
  let mut screen = match initial_limit {
    Some(limit) => Screen::Playing {
      state: GameState::new(limit),
      input: String::new(),
      message: String::from("Guess a number from 0 to 10!"),
    },
    None => Screen::Splash { selected: 0 },
  };

  let mut tick: u64 = 0;

  let res = loop {
    terminal.draw(|frame| draw(frame, &screen, tick))?;

    if event::poll(Duration::from_millis(80))? {
      if let Event::Key(key) = event::read()? {
        if key.kind != KeyEventKind::Press {
          continue;
        }
        if handle_key(&mut screen, key.code) {
          break Ok(());
        }
      }
    }
    tick = tick.wrapping_add(1);
  };

  ratatui::restore();
  res
}
fn draw(frame: &mut Frame, screen: &Screen, tick: u64) {
  let area = frame.area();
  match screen {
    Screen::Splash { selected } => {
      let title_lines: Vec<Line> = TITLE_ART
        .lines()
        .map(|row| {
          let spans: Vec<Span> = row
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
            .collect();
          Line::from(spans)
        })
        .collect();

      let width = TITLE_ART
        .lines()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0) as u16;
      let title_height = title_lines.len() as u16;
      let menu_height = MODES.len() as u16;

      let v_chunks = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(title_height),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(menu_height),
        Constraint::Fill(1),
      ])
      .split(area);

      let h_chunks = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(width),
        Constraint::Fill(1),
      ])
      .split(v_chunks[1]);

      frame.render_widget(Paragraph::new(title_lines), h_chunks[1]);

      let diff_header = Paragraph::new(Span::styled(
        "═══  D I F F I C U L T Y  ═══",
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
      ))
      .alignment(Alignment::Center);
      frame.render_widget(diff_header, v_chunks[3]);

      let menu_h_chunks = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(12),
        Constraint::Fill(1),
      ])
      .split(v_chunks[5]);

      let items: Vec<ListItem> = MODES.iter().map(|m| ListItem::new(m.name)).collect();
      let list = List::new(items)
        .highlight_symbol("▶ ")
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));
      let mut list_state = ListState::default().with_selected(Some(*selected));
      frame.render_stateful_widget(list, menu_h_chunks[1], &mut list_state);
    }
    Screen::Playing {
      state,
      input,
      message,
    } => {
      let text = format!(
        "{message}\n\nLeft to guess: {}\nGuessed: {:?}\n\nYour guess: {input}_",
        state.remaining.len(),
        state.guessed
      );
      let widget = Paragraph::new(text).block(
        Block::default()
          .title("Guessing Game (Esc to quit)")
          .borders(Borders::ALL),
      );
      frame.render_widget(widget, area);
    }
    Screen::Won { attempts } => {
      let text = format!("You WIN in {attempts} attempts!\n\nPlay again? (y / n)");
      let widget =
        Paragraph::new(text).block(Block::default().title("Victory!").borders(Borders::ALL));
      frame.render_widget(widget, area);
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
        let limit = MODES[*selected].limit;
        next_screen = Some(Screen::Playing {
          state: GameState::new(limit),
          input: String::new(),
          message: String::from("Guess a number from 0 to 10!"),
        });
      }
      _ => {}
    },
    Screen::Playing {
      state,
      input,
      message,
    } => match code {
      KeyCode::Char(c) if c.is_ascii_digit() => input.push(c),
      KeyCode::Backspace => {
        input.pop();
      }
      KeyCode::Enter => {
        if let Ok(n) = input.trim().parse::<u8>() {
          match state.guess(n) {
            GuessResult::OutOfRange => *message = String::from("Enter a number from 0 to 10!"),
            GuessResult::AlreadyGuessed => *message = format!("You already guessed {n}!"),
            GuessResult::Correct { left } => *message = format!("Nice! {left} left."),
            GuessResult::Wrong => *message = String::from("Noooooo. Try again =)"),
            GuessResult::Won { attempts } => next_screen = Some(Screen::Won { attempts }),
          }
        } else {
          *message = String::from("Please enter a valid number.");
        }
        input.clear();
      }
      _ => {}
    },
    Screen::Won { .. } => match code {
      KeyCode::Char('y') | KeyCode::Enter => *screen = Screen::Splash { selected: 0 },
      KeyCode::Char('n') => return true,
      _ => {}
    },
  }

  if let Some(next) = next_screen {
    *screen = next;
  }

  false
}

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
  Frame,
  layout::{Alignment, Constraint, Layout},
  style::{Color, Style},
  text::{Line, Span},
  widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};
use std::{io, time::Duration};

use crate::game::{GameState, GuessResult, MODES};

enum Screen {
  Splash {
    initial_limit: Option<u8>,
  },
  ModeSelect {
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
  let mut screen = Screen::Splash { initial_limit };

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
    Screen::Splash { .. } => {
      let title_rows = [
        "   ____ _   _ _____ ____ ____     ____    _    __  __ _____ ",
        "  / ___| | | | ____/ ___/ ___|   / ___|  / \\  |  \\/  | ____|",
        " | |  _| | | |  _| \\___ \\___ \\  | |  _  / _ \\ | |\\/| |  _|  ",
        " | |_| | |_| | |___ ___) |__) | | |_| |/ ___ \\| |  | | |___ ",
        "  \\____|\\___/|_____|____/____/   \\____/_/   \\_\\_|  |_|_____|",
      ];

      let mut lines: Vec<Line> = title_rows
        .iter()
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

      lines.push(Line::from(""));

      let step = (tick % 20) as i16;
      let brightness = if step < 10 {
        50 + step * 20
      } else {
        250 - (step - 10) * 20
      } as u8;
      lines.push(Line::from(Span::styled(
        "Press any key to start",
        Style::default().fg(Color::Rgb(brightness, brightness, brightness)),
      )));

      let chunks = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(lines.len() as u16),
        Constraint::Fill(1),
      ])
      .split(area);

      let widget = Paragraph::new(lines).alignment(Alignment::Center);
      frame.render_widget(widget, chunks[1]);
    }
    Screen::ModeSelect { selected } => {
      let items: Vec<ListItem> = MODES.iter().map(|m| ListItem::new(m.name)).collect();
      let list = List::new(items)
        .block(
          Block::default()
            .title("Choose difficulty (Up/Down, Enter, Esc)")
            .borders(Borders::ALL),
        )
        .highlight_symbol("> ");
      let mut list_state = ListState::default().with_selected(Some(*selected));
      frame.render_stateful_widget(list, area, &mut list_state);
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
    Screen::Splash { initial_limit } => {
      next_screen = Some(match *initial_limit {
        Some(limit) => Screen::Playing {
          state: GameState::new(limit),
          input: String::new(),
          message: String::from("Guess a number from 0 to 10!"),
        },
        None => Screen::ModeSelect { selected: 0 },
      });
    }
    Screen::ModeSelect { selected } => match code {
      KeyCode::Up | KeyCode::Char('k') => *selected = selected.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') => *selected = (*selected + 1).min(MODES.len() - 1),
      KeyCode::Enter => {
        let limit = MODES[*selected].limit;
        *screen = Screen::Playing {
          state: GameState::new(limit),
          input: String::new(),
          message: String::from("Guess a number from 0 to 10!"),
        };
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
      KeyCode::Char('y') | KeyCode::Enter => *screen = Screen::ModeSelect { selected: 0 },
      KeyCode::Char('n') => return true,
      _ => {}
    },
  }

  if let Some(next) = next_screen {
    *screen = next;
  }

  false
}

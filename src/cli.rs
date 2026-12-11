use crate::game::{GameState, GuessResult, Level, MODES, PlayerStats, default_stats_path};
use crate::i18n::{self, Lang};
use crate::settings::{Settings, default_settings_path};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
  Frame,
  layout::{Alignment, Constraint, Layout, Rect},
  style::{Color, Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};
use rust_i18n::t;
use std::time::Duration;

const TITLE_ART: &str = include_str!("splash_title.txt");

enum Screen {
  Splash {
    selected: usize,
  },
  Playing {
    level: Level,
    level_key: String,
    state: GameState,
    input: String,
    message: String,
  },
  Stats,
  CustomSetup {
    min: u8,
    max: u8,
    max_attempts: Option<usize>,
    field: usize,
  },
  Won {
    attempts: usize,
  },
  Lost {
    level: Level,
    secret: u8,
    attempts: usize,
  },
  Settings {
    selected: usize,
  },
}

pub fn run(initial_level: Option<Level>) -> std::io::Result<()> {
  let mut terminal = ratatui::init();
  let stats_path = default_stats_path();
  let mut stats = stats_path
    .as_deref()
    .map(PlayerStats::load)
    .unwrap_or_default();
  let settings_path = default_settings_path();
  let mut settings = settings_path
    .as_deref()
    .map(Settings::load)
    .unwrap_or_default();
  i18n::apply(settings.language);
  let mut screen = match initial_level {
    Some(level) => {
      let level_key = MODES
        .iter()
        .find(|m| std::mem::discriminant(&m.level) == std::mem::discriminant(&level))
        .map(|m| m.name)
        .unwrap_or("Custom")
        .to_string();
      Screen::Playing {
        level,
        level_key,
        state: GameState::new(level),
        input: String::new(),
        message: t!("cli.prompt").to_string(),
      }
    }
    None => Screen::Splash { selected: 0 },
  };
  let mut tick = 0u64;
  let mut confirm_quit = false;

  loop {
    terminal.draw(|frame| draw(frame, &screen, &stats, &settings, tick, confirm_quit))?;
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
        match screen {
          Screen::Stats | Screen::CustomSetup { .. } | Screen::Settings { .. } => {
            screen = Screen::Splash { selected: 0 };
          }
          _ => confirm_quit = true,
        }
      } else if handle_key(
        &mut screen,
        &mut stats,
        &mut settings,
        stats_path.as_deref(),
        settings_path.as_deref(),
        key.code,
      ) {
        break;
      }
    }
    tick = tick.wrapping_add(1);
  }

  ratatui::restore();
  Ok(())
}

fn draw(
  frame: &mut Frame,
  screen: &Screen,
  stats: &PlayerStats,
  settings: &Settings,
  tick: u64,
  confirm_quit: bool,
) {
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
        Constraint::Length((MODES.len() + 4) as u16),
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
          t!("cli.difficulty_header").to_string(),
          Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Center),
        chunks[3],
      );
      let menu_columns = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(18),
        Constraint::Fill(1),
      ])
      .split(chunks[5]);
      let mut items = MODES
        .iter()
        .map(|mode| {
          let style = if matches!(mode.level, Level::Extreme) {
            Style::default().fg(Color::Red)
          } else {
            Style::default()
          };
          ListItem::new(mode.level.label()).style(style)
        })
        .collect::<Vec<_>>();
      items.push(
        ListItem::new(t!("level.custom").to_string()).style(Style::default().fg(Color::Cyan)),
      );
      items.push(ListItem::new(""));
      items.push(
        ListItem::new(t!("cli.stats_item", count = stats.current_streak).to_string())
          .style(Style::default().fg(Color::Green)),
      );
      items.push(
        ListItem::new(t!("cli.settings_title").to_string()).style(Style::default().fg(Color::Blue)),
      );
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
      let guesses = format!("{:?}", state.guesses);
      let text = format!(
        "{message}\n\n{}\n{}\n{}\n\n{}",
        t!("cli.range", min = state.min, max = state.max),
        t!("cli.attempts", attempts = state.attempts, limit = limit),
        t!("cli.guessed", guesses = guesses),
        t!("cli.your_guess", input = input),
      );
      frame.render_widget(
        Paragraph::new(text).block(
          Block::default()
            .title(t!("cli.playing_title").to_string())
            .borders(Borders::ALL),
        ),
        area,
      );
    }
    Screen::Won { attempts } => {
      let text = format!(
        "{}\n\n{}",
        t!("cli.won_detail", attempts = attempts),
        t!("cli.play_again_yn"),
      );
      frame.render_widget(
        Paragraph::new(text).block(
          Block::default()
            .title(t!("cli.victory").to_string())
            .borders(Borders::ALL),
        ),
        area,
      );
    }
    Screen::Lost {
      secret, attempts, ..
    } => {
      let text = format!(
        "{}\n\n{}",
        t!("cli.lost_detail", secret = secret, attempts = attempts),
        t!("cli.lost_restart"),
      );
      frame.render_widget(
        Paragraph::new(text).block(
          Block::default()
            .title(t!("cli.lost_title").to_string())
            .borders(Borders::ALL),
        ),
        area,
      );
    }
    Screen::Stats => {
      let mut lines = vec![
        Line::from(Span::styled(
          t!(
            "cli.stats_streak",
            current = stats.current_streak,
            best = stats.best_streak
          )
          .to_string(),
          Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
      ];
      let mut entries: Vec<(String, String)> = Level::ALL
        .iter()
        .map(|level| (level.stat_key().to_string(), level.label()))
        .collect();
      entries.push(("Custom".to_string(), t!("level.custom").to_string()));
      for (name, label) in &entries {
        let s = stats.by_level.get(name).cloned().unwrap_or_default();
        let best = s
          .best_attempts
          .map(|b| b.to_string())
          .unwrap_or_else(|| "—".to_string());
        lines.push(Line::from(
          t!(
            "cli.stats_row",
            name = label.as_str(),
            won = s.games_won,
            played = s.games_played,
            rate = s.win_rate_pct(),
            best = best.as_str()
          )
          .to_string(),
        ));
      }
      lines.push(Line::from(""));
      lines.push(Line::from(t!("cli.stats_help").to_string()));
      let popup = popup_rect(area, 64, 12);
      frame.render_widget(Clear, popup);
      frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).block(
          Block::default()
            .title(t!("stats.title").to_string())
            .borders(Borders::ALL),
        ),
        popup,
      );
    }
    Screen::CustomSetup {
      min,
      max,
      max_attempts,
      field,
    } => {
      let tries_str = max_attempts
        .map(|a| a.to_string())
        .unwrap_or_else(|| t!("cli.custom_unlimited").to_string());
      let row = |idx: usize, label: String, val: String| {
        let style = if *field == idx {
          Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
        } else {
          Style::default()
        };
        Line::from(Span::styled(format!("{label:<8}{val:>8}"), style))
      };
      let lines = vec![
        row(0, t!("cli.custom_min").to_string(), min.to_string()),
        row(1, t!("cli.custom_max").to_string(), max.to_string()),
        row(2, t!("cli.custom_tries").to_string(), tries_str),
        Line::from(""),
        Line::from(t!("cli.custom_help").to_string()),
      ];
      frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).block(
          Block::default()
            .title(t!("cli.custom_title").to_string())
            .borders(Borders::ALL),
        ),
        area,
      );
    }
    Screen::Settings { selected } => {
      let options = [
        t!("cli.language_follow").to_string(),
        t!("cli.language_en").to_string(),
        t!("cli.language_uk").to_string(),
      ];
      let current = match settings.language {
        None => 0,
        Some(Lang::En) => 1,
        Some(Lang::Uk) => 2,
      };
      let mut lines = vec![
        Line::from(t!("cli.settings_current", language = language_label(settings)).to_string()),
        Line::from(""),
      ];
      for (index, label) in options.iter().enumerate() {
        let style = if index == *selected {
          Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
        } else {
          Style::default()
        };
        let mark = if index == current { "●" } else { " " };
        lines.push(Line::from(Span::styled(format!("{mark} {label}"), style)));
      }
      lines.push(Line::from(""));
      lines.push(Line::from(t!("cli.settings_help").to_string()));
      let popup = popup_rect(area, 54, 10);
      frame.render_widget(Clear, popup);
      frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).block(
          Block::default()
            .title(t!("cli.settings_title").to_string())
            .borders(Borders::ALL),
        ),
        popup,
      );
    }
  }
  if confirm_quit {
    draw_confirm(frame, area);
  }
}

fn popup_rect(area: Rect, width: u16, height: u16) -> Rect {
  let width = width.min(area.width);
  let height = height.min(area.height);
  Rect {
    x: area.x + (area.width - width) / 2,
    y: area.y + (area.height - height) / 2,
    width,
    height,
  }
}

fn draw_confirm(frame: &mut Frame, area: Rect) {
  let popup = popup_rect(area, 34, 5);
  frame.render_widget(Clear, popup);
  frame.render_widget(
    Paragraph::new(t!("cli.confirm_body").to_string())
      .alignment(Alignment::Center)
      .block(
        Block::default()
          .title(t!("cli.confirm_title").to_string())
          .borders(Borders::ALL),
      ),
    popup,
  );
}

fn handle_key(
  screen: &mut Screen,
  stats: &mut PlayerStats,
  settings: &mut Settings,
  stats_path: Option<&std::path::Path>,
  settings_path: Option<&std::path::Path>,
  code: KeyCode,
) -> bool {
  let mut next_screen = None;
  match screen {
    Screen::Splash { selected } => match code {
      KeyCode::Up | KeyCode::Char('k') => {
        let mut next = selected.saturating_sub(1);
        if next == MODES.len() + 1 {
          next = next.saturating_sub(1);
        }
        *selected = next;
      }
      KeyCode::Down | KeyCode::Char('j') => {
        let mut next = *selected + 1;
        if next == MODES.len() + 1 {
          next += 1;
        }
        *selected = next.min(MODES.len() + 3);
      }
      KeyCode::Enter => {
        if *selected < MODES.len() {
          let level = MODES[*selected].level;
          next_screen = Some(Screen::Playing {
            level,
            level_key: MODES[*selected].name.to_string(),
            state: GameState::new(level),
            input: String::new(),
            message: t!("cli.prompt").to_string(),
          });
        } else if *selected == MODES.len() {
          next_screen = Some(Screen::CustomSetup {
            min: 1,
            max: 100,
            max_attempts: Some(10),
            field: 0,
          });
        } else if *selected == MODES.len() + 2 {
          next_screen = Some(Screen::Stats);
        } else if *selected == MODES.len() + 3 {
          let selected = match settings.language {
            None => 0,
            Some(Lang::En) => 1,
            Some(Lang::Uk) => 2,
          };
          next_screen = Some(Screen::Settings { selected });
        }
      }
      _ => {}
    },
    Screen::Stats => {
      if matches!(code, KeyCode::Char('r') | KeyCode::Char('R')) {
        *stats = PlayerStats::default();
        if let Some(path) = stats_path {
          stats.save(path);
        }
      }
    }
    Screen::CustomSetup {
      min,
      max,
      max_attempts,
      field,
    } => match code {
      KeyCode::Up | KeyCode::Char('k') => *field = field.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') => *field = (*field + 1).min(2),
      KeyCode::Left | KeyCode::Char('h') => match *field {
        0 => *min = min.saturating_sub(5).max(1),
        1 => *max = max.saturating_sub(10).max(min.saturating_add(1)),
        _ => {
          *max_attempts = match *max_attempts {
            Some(n) if n > 1 => Some(n - 1),
            Some(_) => None,
            None => Some(20),
          };
        }
      },
      KeyCode::Right | KeyCode::Char('l') => match *field {
        0 => *min = (*min + 5).min(max.saturating_sub(1)),
        1 => *max = (*max + 10).min(250),
        _ => {
          *max_attempts = match *max_attempts {
            Some(n) => Some((n + 1).min(50)),
            None => Some(1),
          };
        }
      },
      KeyCode::Enter => {
        let state = GameState::new_custom(*min, *max, *max_attempts);
        next_screen = Some(Screen::Playing {
          level: Level::Hard,
          level_key: "Custom".to_string(),
          state,
          input: String::new(),
          message: format!(
            "{} {}",
            t!("cli.range", min = min, max = max),
            t!("cli.prompt")
          ),
        });
      }
      _ => {}
    },
    Screen::Playing {
      level,
      level_key,
      state,
      input,
      message,
    } => {
      let level = *level;
      let finished = state.won() || state.lost();
      match code {
        _ if finished => {}
        KeyCode::Char('h') | KeyCode::Char('H') => {
          if let Some(hint) = state.use_hint() {
            *message = hint.to_string();
          } else {
            *message = t!("cli.hint_used").to_string();
          }
        }
        KeyCode::Char(ch) if ch.is_ascii_digit() => input.push(ch),
        KeyCode::Backspace => {
          input.pop();
        }
        KeyCode::Enter => {
          match input.trim().parse::<u8>() {
            Ok(n) if state.guesses.contains(&n) => {
              *message = t!("cli.already_guessed", number = n).to_string()
            }
            Ok(n) => match state.guess(n) {
              GuessResult::OutOfRange => *message = t!("cli.out_of_range").to_string(),
              GuessResult::TooHigh => *message = t!("cli.too_high").to_string(),
              GuessResult::TooLow => *message = t!("cli.too_low").to_string(),
              GuessResult::Won { attempts } => {
                stats.record_win(level_key, attempts);
                if let Some(path) = stats_path {
                  stats.save(path);
                }
                next_screen = Some(Screen::Won { attempts });
              }
              GuessResult::Lost { secret, attempts } => {
                stats.record_loss(level_key);
                if let Some(path) = stats_path {
                  stats.save(path);
                }
                next_screen = Some(Screen::Lost {
                  level,
                  secret,
                  attempts,
                })
              }
            },
            Err(_) => *message = t!("cli.enter_number").to_string(),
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
        let level_key = MODES
          .iter()
          .find(|m| std::mem::discriminant(&m.level) == std::mem::discriminant(&level))
          .map(|m| m.name)
          .unwrap_or("Custom")
          .to_string();
        next_screen = Some(Screen::Playing {
          level,
          level_key,
          state: GameState::new(level),
          input: String::new(),
          message: t!("cli.prompt").to_string(),
        });
      }
      KeyCode::Char('n') => next_screen = Some(Screen::Splash { selected: 0 }),
      _ => {}
    },
    Screen::Settings { selected } => match code {
      KeyCode::Up | KeyCode::Char('k') => *selected = selected.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') => *selected = (*selected + 1).min(2),
      KeyCode::Enter => {
        let choice = match *selected {
          0 => None,
          1 => Some(Lang::En),
          _ => Some(Lang::Uk),
        };
        settings.language = choice;
        if let Some(path) = settings_path {
          settings.save(path);
        }
        i18n::apply(choice);
        next_screen = Some(Screen::Splash { selected: 0 });
      }
      _ => {}
    },
  }
  if let Some(next) = next_screen {
    *screen = next;
  }
  false
}

fn language_label(settings: &Settings) -> String {
  match settings.language {
    None => t!("cli.language_follow").to_string(),
    Some(Lang::En) => t!("cli.language_en").to_string(),
    Some(Lang::Uk) => t!("cli.language_uk").to_string(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn playing(level: Level) -> Screen {
    Screen::Playing {
      level,
      level_key: "Medium".to_string(),
      state: GameState::new(level),
      input: String::new(),
      message: String::new(),
    }
  }

  fn test_key(screen: &mut Screen, code: KeyCode) -> bool {
    rust_i18n::set_locale("en");
    let mut stats = PlayerStats::default();
    let mut settings = Settings::default();
    handle_key(screen, &mut stats, &mut settings, None, None, code)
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
      test_key(&mut screen, KeyCode::Char(ch));
    }
    test_key(&mut screen, KeyCode::Enter);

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
      test_key(&mut screen, KeyCode::Char(ch));
    }
    test_key(&mut screen, KeyCode::Enter);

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
    test_key(&mut screen, KeyCode::Char('x'));
    test_key(&mut screen, KeyCode::Enter);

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
        test_key(&mut screen, KeyCode::Char(ch));
      }
      test_key(&mut screen, KeyCode::Enter);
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
      test_key(screen, KeyCode::Char(ch));
    }
    test_key(screen, KeyCode::Enter);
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
    test_key(&mut screen, KeyCode::Char('y'));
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
    test_key(&mut screen, KeyCode::Char('n'));
    assert!(matches!(screen, Screen::Splash { selected: 0 }));
  }
}

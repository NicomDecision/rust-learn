use crate::game::{GameState, GuessResult, MODES};
use gpui::{
  App, Context, FocusHandle, Focusable, HighlightStyle, KeyDownEvent, Render, StyledText, div,
  prelude::*, px, rgb,
};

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

pub struct GuessGameApp {
  screen: Screen,
  focus_handle: FocusHandle,
  tick: u64,
}

impl GuessGameApp {
  pub fn new(initial_limit: Option<u8>, cx: &mut Context<Self>) -> Self {
    let screen = match initial_limit {
      Some(limit) => playing_screen(limit),
      None => Screen::Splash { selected: 0 },
    };
    Self {
      screen,
      focus_handle: cx.focus_handle(),
      tick: 0,
    }
  }

  fn handle_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
    let key = event.keystroke.key.as_str();
    let mut next_screen: Option<Screen> = None;

    if key == "escape" {
      cx.quit();
      return;
    }

    match &mut self.screen {
      Screen::Splash { selected } => match key {
        "up" | "k" => *selected = selected.saturating_sub(1),
        "down" | "j" => *selected = (*selected + 1).min(MODES.len() - 1),
        "enter" => {
          let limit = MODES[*selected].limit;
          next_screen = Some(playing_screen(limit));
        }
        _ => {}
      },
      Screen::Playing {
        state,
        input,
        message,
      } => match key {
        "backspace" => {
          input.pop();
        }
        "enter" => {
          if let Ok(n) = input.trim().parse::<u8>() {
            match state.guess(n) {
              GuessResult::OutOfRange => *message = "Enter a number from 0 to 10!".into(),
              GuessResult::AlreadyGuessed => *message = format!("You already guessed {n}!"),
              GuessResult::Correct { left } => *message = format!("Nice! {left} left."),
              GuessResult::Wrong => *message = "Noooooo. Try again =)".into(),
              GuessResult::Won { attempts } => next_screen = Some(Screen::Won { attempts }),
            }
          } else {
            *message = "Please enter a valid number.".into();
          }
          input.clear();
        }
        key
          if key.chars().count() == 1 && key.chars().next().is_some_and(|c| c.is_ascii_digit()) =>
        {
          input.push_str(key);
        }
        _ => {}
      },
      Screen::Won { .. } => match key {
        "enter" | "y" => next_screen = Some(Screen::Splash { selected: 0 }),
        "n" => cx.quit(),
        _ => {}
      },
    }
    if let Some(next) = next_screen {
      self.screen = next;
    }
    cx.notify();
  }

  fn splash(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
    let selected = match self.screen {
      Screen::Splash { selected } => selected,
      _ => 0,
    };

    let mut column = 0;
    let highlights = TITLE_ART.char_indices().filter_map(|(start, ch)| {
      if ch == '\n' {
        column = 0;
        return None;
      }
      let current_column = column;
      column += 1;
      if ch.is_whitespace() {
        return None;
      }
      let wave = ((current_column as u64 + self.tick / 5) % 24) as i16;
      let brightness = if wave < 12 {
        70 + wave * 15
      } else {
        250 - (wave - 12) * 15
      } as u8;
      Some((
        start..start + ch.len_utf8(),
        HighlightStyle {
          color: Some(rgb(((brightness as u32) << 16) | ((brightness as u32) << 8) | 0xff).into()),
          font_weight: Some(gpui::FontWeight::BLACK),
          ..Default::default()
        },
      ))
    });

    let mut menu = div().flex().flex_col().items_center().gap_2();

    for (index, mode) in MODES.iter().enumerate() {
      let background = if index == selected {
        rgb(0x365d9d)
      } else {
        rgb(0x30343b)
      };
      let mode_name = mode.name;
      let mode_limit = mode.limit;
      menu = menu.child(
        div()
          .id(("mode", index))
          .w(px(220.0))
          .h(px(44.0))
          .flex()
          .justify_center()
          .items_center()
          .rounded_md()
          .bg(background)
          .text_color(rgb(0xffffff))
          .text_lg()
          .cursor_pointer()
          .child(format!("{mode_name}"))
          .on_click(cx.listener(move |this, _, _, cx| {
            this.screen = playing_screen(mode_limit);
            cx.notify();
          })),
      );
    }

    div()
      .size_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_6()
      .bg(rgb(0x181a20))
      .child(
        div()
          .text_size(px(12.0))
          .font_family("Noto Sans Mono")
          .font_weight(gpui::FontWeight::BLACK)
          .text_color(rgb(0x7ea2ff))
          .child(StyledText::new(TITLE_ART).with_highlights(highlights)),
      )
      .child(
        div()
          .text_sm()
          .text_color(rgb(0xff6b6b))
          .child("═══  D I F F I C U L T Y  ═══"),
      )
      .child(menu)
      .into_any_element()
  }

  fn playing(&self) -> gpui::AnyElement {
    let (state, input, message) = match &self.screen {
      Screen::Playing {
        state,
        input,
        message,
      } => (state, input, message),
      _ => unreachable!(),
    };

    div()
      .size_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_4()
      .bg(rgb(0x181a20))
      .child(
        div()
          .text_2xl()
          .font_weight(gpui::FontWeight::BOLD)
          .text_color(rgb(0xffffff))
          .child("GUESSING GAME"),
      )
      .child(
        div()
          .text_lg()
          .text_color(rgb(0xd8dbe2))
          .child(message.clone()),
      )
      .child(
        div()
          .text_color(rgb(0x9aa0aa))
          .child(format!("Left to guess: {}", state.remaining.len())),
      )
      .child(
        div()
          .text_color(rgb(0x9aa0aa))
          .child(format!("Guessed: {:?}", state.guessed)),
      )
      .child(
        div()
          .w(px(300.0))
          .h(px(56.0))
          .flex()
          .items_center()
          .px_4()
          .border_1()
          .border_color(rgb(0x5a6475))
          .rounded_md()
          .bg(rgb(0x23262d))
          .text_xl()
          .text_color(rgb(0xffffff))
          .child(format!("{input}_")),
      )
      .child(
        div()
          .text_sm()
          .text_color(rgb(0x777d88))
          .child("Type 0-10, Enter to submit, Esc to quit"),
      )
      .into_any_element()
  }

  fn won(&self, attempts: usize) -> gpui::AnyElement {
    div()
      .size_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_5()
      .bg(rgb(0x181a20))
      .child(
        div()
          .text_3xl()
          .font_weight(gpui::FontWeight::BOLD)
          .text_color(rgb(0x63d297))
          .child("YOU WIN!"),
      )
      .child(
        div()
          .text_xl()
          .text_color(rgb(0xffffff))
          .child(format!("{attempts} attempts")),
      )
      .child(
        div()
          .text_color(rgb(0x9aa0aa))
          .child("Enter to return, Y to replay, or N/Esc to quit"),
      )
      .into_any_element()
  }
}

impl Focusable for GuessGameApp {
  fn focus_handle(&self, _: &App) -> FocusHandle {
    self.focus_handle.clone()
  }
}

impl Render for GuessGameApp {
  fn render(
    &mut self,
    window: &mut gpui::Window,
    cx: &mut Context<Self>,
  ) -> impl gpui::IntoElement {
    if matches!(self.screen, Screen::Splash { .. }) && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        this.tick = this.tick.wrapping_add(1);
        cx.notify();
      });
    }

    let content = match &self.screen {
      Screen::Splash { .. } => self.splash(cx),
      Screen::Playing { .. } => self.playing(),
      Screen::Won { attempts } => self.won(*attempts),
    };

    div()
      .key_context("GuessGame")
      .track_focus(&self.focus_handle)
      .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
        this.handle_key(event, cx);
      }))
      .size_full()
      .child(content)
  }
}

fn playing_screen(limit: u8) -> Screen {
  Screen::Playing {
    state: GameState::new(limit),
    input: String::new(),
    message: "Guess a number from 0 to 10!".into(),
  }
}

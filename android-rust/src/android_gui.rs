use crate::game::{GameState, GuessResult, MODES};
use gpui::{
  Context, FontWeight, HighlightStyle, Render, StyledText, Window, div, prelude::*, px, rgb,
};

const TITLE_ART: &str = include_str!("../../src/splash_title.txt");

enum Screen {
  Difficulty,
  Playing { state: GameState, message: String },
  Won { attempts: usize },
}

pub struct AndroidGuessGame {
  screen: Screen,
  tick: u64,
}

impl AndroidGuessGame {
  pub fn new() -> Self {
    Self {
      screen: Screen::Difficulty,
      tick: 0,
    }
  }

  fn start_game(&mut self, limit: u8, cx: &mut Context<Self>) {
    self.screen = Screen::Playing {
      state: GameState::new(limit),
      message: "Tap a number to guess".into(),
    };
    cx.notify();
  }

  fn guess(&mut self, number: u8, cx: &mut Context<Self>) {
    let mut won = None;
    if let Screen::Playing { state, message } = &mut self.screen {
      match state.guess(number) {
        GuessResult::OutOfRange => *message = "Choose a number from 0 to 10".into(),
        GuessResult::AlreadyGuessed => *message = format!("You already guessed {number}"),
        GuessResult::Correct { left } => *message = format!("Nice! {left} left."),
        GuessResult::Wrong => *message = "Not this time. Try again!".into(),
        GuessResult::Won { attempts } => won = Some(attempts),
      }
    }
    if let Some(attempts) = won {
      self.screen = Screen::Won { attempts };
    }
    cx.notify();
  }

  fn number_button(&self, number: u8, cx: &mut Context<Self>) -> impl IntoElement {
    div()
      .id(("guess", usize::from(number)))
      .w(px(48.0))
      .h(px(48.0))
      .flex()
      .items_center()
      .justify_center()
      .rounded_md()
      .bg(rgb(0x30343b))
      .text_color(rgb(0xffffff))
      .cursor_pointer()
      .child(number.to_string())
      .on_click(cx.listener(move |this, _, _, cx| this.guess(number, cx)))
  }
}

impl Render for AndroidGuessGame {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    if matches!(self.screen, Screen::Difficulty) && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        this.tick = this.tick.wrapping_add(1);
        cx.notify();
      });
    }

    let content = match &self.screen {
      Screen::Difficulty => {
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
              color: Some(
                rgb(((brightness as u32) << 16) | ((brightness as u32) << 8) | 0xff).into(),
              ),
              font_weight: Some(FontWeight::BLACK),
              ..Default::default()
            },
          ))
        });

        let mut modes = div().flex().flex_col().items_center().gap_3();
        for mode in MODES.iter() {
          let limit = mode.limit;
          let button = div()
            .id(("mode", usize::from(limit)))
            .w(px(220.0))
            .h(px(52.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .bg(rgb(0x365d9d))
            .text_color(rgb(0xffffff))
            .cursor_pointer()
            .child(format!("{}", mode.name))
            .on_click(cx.listener(move |this, _, _, cx| this.start_game(limit, cx)));
          modes = modes.child(button);
        }
        div()
          .flex()
          .flex_col()
          .items_center()
          .gap_6()
          .child(
            div()
              .text_size(px(4.5))
              .font_family("Droid Sans Mono")
              .font_weight(FontWeight::BLACK)
              .text_color(rgb(0x7ea2ff))
              .child(StyledText::new(TITLE_ART).with_highlights(highlights)),
          )
          .child(div().text_lg().child("Choose a difficulty"))
          .child(modes)
      }
      Screen::Playing { state, message } => {
        let mut number_grid = div().flex().flex_col().gap_2();
        for start in [0_u8, 4, 8] {
          let mut row = div().flex().gap_2();
          for number in start..=(start + 3).min(10) {
            row = row.child(self.number_button(number, cx));
          }
          number_grid = number_grid.child(row);
        }
        div()
          .flex()
          .flex_col()
          .items_center()
          .gap_4()
          .child(div().text_xl().child(message.clone()))
          .child(
            div()
              .text_sm()
              .child(format!("Left to guess: {}", state.remaining.len())),
          )
          .child(
            div()
              .text_sm()
              .child(format!("Guessed: {:?}", state.guessed)),
          )
          .child(number_grid)
      }
      Screen::Won { attempts } => {
        let replay = div()
          .id("replay")
          .w(px(220.0))
          .h(px(52.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .bg(rgb(0x365d9d))
          .text_color(rgb(0xffffff))
          .cursor_pointer()
          .child("Play again")
          .on_click(cx.listener(|this, _, _, cx| {
            this.screen = Screen::Difficulty;
            cx.notify();
          }));
        div()
          .flex()
          .flex_col()
          .items_center()
          .gap_5()
          .child(div().text_3xl().child("You win!"))
          .child(div().text_lg().child(format!("{attempts} attempts")))
          .child(replay)
      }
    };

    div()
      .size_full()
      .flex()
      .flex_col()
      .items_center()
      .justify_center()
      .gap_6()
      .bg(rgb(0x181a20))
      .text_color(rgb(0xffffff))
      .child(content)
  }
}

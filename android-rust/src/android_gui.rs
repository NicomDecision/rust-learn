use crate::game::{GameState, GuessResult, MODES};
use gpui::{
  Context, FontWeight, HighlightStyle, Render, StyledText, Window, div, prelude::*, px, rgb,
};
use gpui_kit::component::{
  Icon,
  theme::{Theme, ThemeMode},
};

const TITLE_ART: &str = include_str!("../../src/splash_title.txt");
const SUN_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42M2 12h2m16 0h2M4.93 19.07l1.42-1.42m11.3-11.3 1.42-1.42"/></svg>"#;
const MOON_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20.9 13A9 9 0 0 1 11 3.1 9 9 0 1 0 20.9 13Z"/></svg>"#;
const LIGHT_TITLE_COLORS: [u32; 4] = [0x6d28d9, 0x1d4ed8, 0x0f766e, 0xbe185d];

enum Screen {
  Difficulty,
  Playing { state: GameState, message: String },
  Won { attempts: usize },
}

pub struct AndroidGuessGame {
  screen: Screen,
  title_art: String,
  tick: u64,
  theme_override: bool,
}

impl AndroidGuessGame {
  pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
    let dark = Theme::global(cx).is_dark();
    #[cfg(target_os = "android")]
    if let Some(window) =
      gpui_mobile::android::jni::platform().and_then(|platform| platform.primary_window())
    {
      window.set_appearance(if dark {
        gpui_mobile::android::window::WindowAppearance::Dark
      } else {
        gpui_mobile::android::window::WindowAppearance::Light
      });
    }

    let this = Self {
      screen: Screen::Difficulty,
      title_art: TITLE_ART.replace('█', "#"),
      tick: 0,
      theme_override: false,
    };
    cx.observe_window_appearance(window, |this, window, cx| {
      if !this.theme_override {
        Theme::sync_system_appearance(Some(window), cx);
        cx.notify();
      }
    })
    .detach();
    this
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

  fn number_button(&self, number: u8, dark: bool, cx: &mut Context<Self>) -> impl IntoElement {
    div()
      .id(("guess", usize::from(number)))
      .w(px(48.0))
      .h(px(48.0))
      .flex()
      .items_center()
      .justify_center()
      .rounded_md()
      .bg(rgb(if dark { 0x30343b } else { 0xe2e8f0 }))
      .text_color(rgb(if dark { 0xffffff } else { 0x1e293b }))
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

    let dark = Theme::global(cx).is_dark();
    #[cfg(target_os = "android")]
    gpui_mobile::set_system_chrome(&gpui_mobile::SystemChromeStyle {
      status_bar_color: Some(if dark { 0x181a20 } else { 0xf5f7fb }),
      status_bar_style: if dark {
        gpui_mobile::StatusBarContentStyle::Light
      } else {
        gpui_mobile::StatusBarContentStyle::Dark
      },
      navigation_bar_color: None,
    });

    let content = match &self.screen {
      Screen::Difficulty => {
        let mut column = 0;
        let title_highlights = self.title_art.char_indices().filter_map(|(start, ch)| {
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
          let color = if dark {
            ((brightness as u32) << 16) | ((brightness as u32) << 8) | 0xff
          } else {
            LIGHT_TITLE_COLORS[(wave as usize / 6) % LIGHT_TITLE_COLORS.len()]
          };
          Some((
            start..start + ch.len_utf8(),
            HighlightStyle {
              color: Some(rgb(color).into()),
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
              .text_size(px(7.0))
              .font_family("Droid Sans Mono")
              .font_weight(FontWeight::EXTRA_BOLD)
              .text_color(rgb(if dark { 0xff4d4d } else { 0x124bb5 }))
              .child(StyledText::new(&self.title_art).with_highlights(title_highlights)),
          )
          .child(
            div()
              .text_lg()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(0xff3030))
              .child("-= DIFFICULTY =-"),
          )
          .child(modes)
      }
      Screen::Playing { state, message } => {
        let mut number_grid = div().flex().flex_col().gap_2();
        for start in [0_u8, 4, 8] {
          let mut row = div().flex().gap_2();
          for number in start..=(start + 3).min(10) {
            row = row.child(self.number_button(number, dark, cx));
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
              .text_color(rgb(if dark { 0xb8c0cc } else { 0x596579 }))
              .child(format!("Left to guess: {}", state.remaining.len())),
          )
          .child(
            div()
              .text_sm()
              .text_color(rgb(if dark { 0xb8c0cc } else { 0x596579 }))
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

    let theme_button = div()
      .id("theme-toggle")
      .w(px(44.0))
      .h(px(44.0))
      .flex()
      .items_center()
      .justify_center()
      .rounded_md()
      .bg(rgb(if dark { 0x30343b } else { 0xe2e8f0 }))
      .text_color(rgb(if dark { 0xffc857 } else { 0x315ea8 }))
      .cursor_pointer()
      .child(
        Icon::default()
          .data(if dark { SUN_ICON } else { MOON_ICON })
          .text_color(rgb(if dark { 0xffc857 } else { 0x315ea8 }))
          .w(px(24.0))
          .h(px(24.0)),
      )
      .on_click(cx.listener(|this, _, _, cx| {
        let mode = if Theme::global(cx).is_dark() {
          ThemeMode::Light
        } else {
          ThemeMode::Dark
        };
        this.theme_override = true;
        Theme::change(mode, None, cx);
        cx.notify();
      }));

    let content_area = div()
      .w_full()
      .flex_1()
      .flex()
      .flex_col()
      .items_center()
      .justify_center()
      .gap_6()
      .child(content);

    div()
      .size_full()
      .flex()
      .flex_col()
      .bg(rgb(if dark { 0x181a20 } else { 0xf5f7fb }))
      .text_color(rgb(if dark { 0xffffff } else { 0x172033 }))
      .child(
        div()
          .w_full()
          .h(px(80.0))
          .flex()
          .items_end()
          .justify_end()
          .p(px(8.0))
          .child(theme_button),
      )
      .child(content_area)
  }
}

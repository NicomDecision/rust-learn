use crate::game::{GameState, GuessResult, MODES};
use gpui_kit::{
  component::{
    Sizable, TitleBar,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{Input, InputEvent, InputState},
    theme::{Theme, ThemeMode},
  },
  *,
};

const TITLE_ART: &str = include_str!("splash_title.txt");

#[derive(Clone, Copy)]
struct Palette {
  background: u32,
  title_bar: u32,
  title_foreground: u32,
  foreground: u32,
  secondary: u32,
  muted: u32,
  hint: u32,
  surface: u32,
  border: u32,
  menu_background: u32,
  menu_foreground: u32,
}

impl Palette {
  fn new(dark: bool) -> Self {
    if dark {
      Self {
        background: 0x181a20,
        title_bar: 0x181a20,
        title_foreground: 0xd8dbe2,
        foreground: 0xffffff,
        secondary: 0xd8dbe2,
        muted: 0x9aa0aa,
        hint: 0x777d88,
        surface: 0x23262d,
        border: 0x5a6475,
        menu_background: 0x30343b,
        menu_foreground: 0xffffff,
      }
    } else {
      Self {
        background: 0xf6f7fb,
        title_bar: 0xf0f2f6,
        title_foreground: 0x202633,
        foreground: 0x202633,
        secondary: 0x3c4656,
        muted: 0x687386,
        hint: 0x7d8798,
        surface: 0xffffff,
        border: 0xd2d8e2,
        menu_background: 0xe7ebf2,
        menu_foreground: 0x30394a,
      }
    }
  }
}

enum Screen {
  Splash { selected: usize },
  Playing { state: GameState, message: String },
  Won { attempts: usize },
}

pub struct GuessGameApp {
  screen: Screen,
  focus_handle: FocusHandle,
  input_state: Entity<InputState>,
  _subscriptions: Vec<Subscription>,
  tick: u64,
}

impl GuessGameApp {
  pub fn new(initial_limit: Option<u8>, window: &mut Window, cx: &mut Context<Self>) -> Self {
    let screen = match initial_limit {
      Some(limit) => playing_screen(limit),
      None => Screen::Splash { selected: 0 },
    };
    let focus_handle = cx.focus_handle();
    let input_state =
      cx.new(|cx| InputState::new(window, cx).placeholder("Enter a number from 0 to 10"));
    let input_subscription = cx.subscribe_in(&input_state, window, {
      let input_state = input_state.clone();
      move |_, _, event: &InputEvent, window, cx| {
        if matches!(event, InputEvent::Change) {
          let value = input_state.read(cx).value();
          let digits = ascii_digits(&value);
          if digits != value.as_ref() {
            input_state.update(cx, |state, cx| state.set_value(digits, window, cx));
          }
        }
      }
    });
    if matches!(screen, Screen::Splash { .. }) {
      window.focus(&focus_handle, cx);
    } else {
      input_state.update(cx, |state, cx| state.focus(window, cx));
    }

    Self {
      screen,
      focus_handle,
      input_state,
      _subscriptions: vec![input_subscription],
      tick: 0,
    }
  }

  fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    let key = event.keystroke.key.as_str();
    let mut next_screen: Option<Screen> = None;
    let mut submitting_guess = false;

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
      Screen::Playing { state, message } => match key {
        "enter" => {
          submitting_guess = true;
          let input = self.input_state.read(cx).value();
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
        }
        _ => {}
      },
      Screen::Won { .. } => match key {
        "enter" | "y" => next_screen = Some(Screen::Splash { selected: 0 }),
        "n" => cx.quit(),
        _ => {}
      },
    }

    if submitting_guess {
      self
        .input_state
        .update(cx, |state, cx| state.set_value("", window, cx));
    }
    if let Some(next) = next_screen {
      self.screen = next;
    }

    match self.screen {
      Screen::Playing { .. } => {
        self
          .input_state
          .update(cx, |state, cx| state.focus(window, cx));
      }
      Screen::Splash { .. } | Screen::Won { .. } => window.focus(&self.focus_handle, cx),
    }
    cx.notify();
  }

  fn splash(&mut self, cx: &mut Context<Self>, palette: Palette) -> AnyElement {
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
          font_weight: Some(FontWeight::BLACK),
          ..Default::default()
        },
      ))
    });

    let mut menu = div().flex().flex_col().items_center().gap_2();

    for (index, mode) in MODES.iter().enumerate() {
      let background = if index == selected {
        rgb(0xffffff)
      } else {
        rgb(palette.secondary)
      };
      let button = Button::new(("mode", index))
        .label(mode.name)
        .custom(
          ButtonCustomVariant::new(cx)
            .color(background.into())
            .foreground(
              rgb(if index == selected {
                0xffffff
              } else {
                palette.menu_foreground
              })
              .into(),
            )
            .hover(background.into())
            .active(background.into()),
        )
        .w(px(220.0))
        .h(px(44.0))
        .text_lg()
        .rounded(px(4.0));
      let mode_limit = mode.limit;
      menu = menu.child(button.on_click(cx.listener(move |this, _, window, cx| {
        this.start_game(mode_limit, window, cx);
      })));
    }

    div()
      .flex_1()
      .w_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_6()
      .bg(rgb(palette.background))
      .child(
        div()
          .text_size(px(12.0))
          .font_family("Noto Sans Mono")
          .font_weight(FontWeight::BLACK)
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

  fn playing(&self, palette: Palette) -> AnyElement {
    let (state, message) = match &self.screen {
      Screen::Playing { state, message } => (state, message),
      _ => unreachable!(),
    };

    div()
      .flex_1()
      .w_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_4()
      .bg(rgb(palette.background))
      .child(
        div()
          .text_2xl()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.foreground))
          .child("GUESSING GAME"),
      )
      .child(
        div()
          .text_lg()
          .text_color(rgb(palette.secondary))
          .child(message.clone()),
      )
      .child(
        div()
          .text_color(rgb(palette.muted))
          .child(format!("Left to guess: {}", state.remaining.len())),
      )
      .child(
        div()
          .text_color(rgb(palette.muted))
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
          .border_color(rgb(palette.border))
          .rounded_md()
          .bg(rgb(palette.surface))
          .child(
            Input::new(&self.input_state)
              .appearance(false)
              .w_full()
              .text_xl()
              .text_color(rgb(palette.foreground)),
          ),
      )
      .child(
        div()
          .text_sm()
          .text_color(rgb(palette.hint))
          .child("Type 0-10, Enter to submit, Esc to quit"),
      )
      .into_any_element()
  }

  fn won(&self, attempts: usize, palette: Palette) -> AnyElement {
    div()
      .flex_1()
      .w_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_5()
      .bg(rgb(palette.background))
      .child(
        div()
          .text_3xl()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(0x63d297))
          .child("YOU WIN!"),
      )
      .child(
        div()
          .text_xl()
          .text_color(rgb(palette.foreground))
          .child(format!("{attempts} attempts")),
      )
      .child(
        div()
          .text_color(rgb(palette.muted))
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
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    if matches!(self.screen, Screen::Splash { .. }) && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        this.tick = this.tick.wrapping_add(1);
        cx.notify();
      });
    }

    let dark = Theme::global(cx).is_dark();
    let palette = Palette::new(dark);
    let content = match &self.screen {
      Screen::Splash { .. } => self.splash(cx, palette),
      Screen::Playing { .. } => self.playing(palette),
      Screen::Won { attempts } => self.won(*attempts, palette),
    };

    let theme_button = Button::new("theme-switch")
      .label(if dark { "Light theme" } else { "Dark theme" })
      .small()
      .on_click(cx.listener(|_, _, _, cx| {
        let mode = if Theme::global(cx).is_dark() {
          ThemeMode::Light
        } else {
          ThemeMode::Dark
        };
        Theme::change(mode, None, cx);
      }));

    div()
      .key_context("GuessGame")
      .track_focus(&self.focus_handle)
      .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
        this.handle_key(event, window, cx);
      }))
      .flex()
      .flex_col()
      .size_full()
      .child(
        TitleBar::new()
          .bg(rgb(palette.title_bar))
          .border_color(rgb(palette.title_bar))
          .text_color(rgb(palette.title_foreground))
          .child("Guessing Game")
          .child(theme_button),
      )
      .child(content)
  }
}

impl GuessGameApp {
  fn start_game(&mut self, limit: u8, window: &mut Window, cx: &mut Context<Self>) {
    self.screen = playing_screen(limit);
    self.input_state.update(cx, |state, cx| {
      state.set_value("", window, cx);
      state.focus(window, cx);
    });
    cx.notify();
  }
}

fn playing_screen(limit: u8) -> Screen {
  Screen::Playing {
    state: GameState::new(limit),
    message: "Guess a number from 0 to 10!".into(),
  }
}

fn ascii_digits(value: &str) -> String {
  value.chars().filter(char::is_ascii_digit).collect()
}

#[cfg(test)]
mod tests {
  use super::ascii_digits;

  #[test]
  fn guess_input_keeps_only_ascii_digits() {
    assert_eq!(ascii_digits("a1 0\n٢"), "10");
  }
}

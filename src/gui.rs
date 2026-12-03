use crate::game::{GameState, GuessResult, MODES};
#[path = "gui_theme.rs"]
mod gui_theme;
use gpui_kit::{
  component::{
    Sizable, TitleBar,
    button::Button,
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
  accent: u32,
  disabled_surface: u32,
  disabled_foreground: u32,
}

impl Palette {
  fn new(dark: bool) -> Self {
    let common = gui_theme::GuiPalette::new(dark);
    if dark {
      Self {
        background: common.background,
        title_bar: 0x181a20,
        title_foreground: 0xd8dbe2,
        foreground: common.foreground,
        secondary: 0xd8dbe2,
        muted: common.muted,
        hint: 0x777d88,
        surface: common.surface,
        border: common.border,
        menu_background: 0x30343b,
        menu_foreground: 0xffffff,
        accent: common.accent,
        disabled_surface: common.disabled_surface,
        disabled_foreground: common.disabled_foreground,
      }
    } else {
      Self {
        background: common.background,
        title_bar: 0xf0f2f6,
        title_foreground: 0x202633,
        foreground: common.foreground,
        secondary: 0x3c4656,
        muted: common.muted,
        hint: 0x7d8798,
        surface: common.surface,
        border: common.border,
        menu_background: 0xe7ebf2,
        menu_foreground: 0x30394a,
        accent: common.accent,
        disabled_surface: common.disabled_surface,
        disabled_foreground: common.disabled_foreground,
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
  tick: u64,
}

impl GuessGameApp {
  pub fn new(initial_limit: Option<u8>, window: &mut Window, cx: &mut Context<Self>) -> Self {
    let screen = match initial_limit {
      Some(limit) => playing_screen(limit),
      None => Screen::Splash { selected: 0 },
    };
    let focus_handle = cx.focus_handle();
    window.focus(&focus_handle, cx);

    Self {
      screen,
      focus_handle,
      tick: 0,
    }
  }

  fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    let key = event.keystroke.key.as_str();
    let mut next_screen: Option<Screen> = None;
    let mut guess_to_submit = None;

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
      Screen::Playing { .. } => {
        guess_to_submit = key.parse::<u8>().ok().filter(|number| *number <= 10);
      }
      Screen::Won { .. } => match key {
        "enter" | "y" => next_screen = Some(Screen::Splash { selected: 0 }),
        "n" => cx.quit(),
        _ => {}
      },
    }

    if let Some(number) = guess_to_submit {
      self.guess(number, cx);
    }
    if let Some(next) = next_screen {
      self.screen = next;
    }

    window.focus(&self.focus_handle, cx);
    cx.notify();
  }

  fn splash(&mut self, cx: &mut Context<Self>, palette: Palette) -> AnyElement {
    let selected = match self.screen {
      Screen::Splash { selected } => selected,
      _ => 0,
    };

    let dark = Theme::global(cx).is_dark();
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
      Some((
        start..start + ch.len_utf8(),
        HighlightStyle {
          color: Some(rgb(gui_theme::title_wave_color(dark, wave)).into()),
          font_weight: Some(FontWeight::BLACK),
          ..Default::default()
        },
      ))
    });

    let mut menu = div().flex().flex_col().items_center().gap_3();

    for (index, mode) in MODES.iter().enumerate() {
      let background = if index == selected {
        rgb(gui_theme::PRIMARY)
      } else {
        rgb(palette.menu_background)
      };
      let button = div()
        .id(("mode", index))
        .w(px(220.0))
        .h(px(52.0))
        .flex()
        .justify_center()
        .items_center()
        .rounded_md()
        .bg(background)
        .text_color(rgb(if index == selected {
          0xffffff
        } else {
          palette.menu_foreground
        }))
        .text_lg()
        .cursor_pointer()
        .child(mode.name);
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

  fn playing(&self, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
    let (state, message) = match &self.screen {
      Screen::Playing { state, message } => (state, message),
      _ => unreachable!(),
    };

    let mut guessed_numbers = div()
      .h(px(80.0))
      .flex()
      .flex_wrap()
      .items_center()
      .justify_center()
      .gap_2();
    for number in &state.guessed {
      guessed_numbers = guessed_numbers.child(
        div()
          .w(px(40.0))
          .h(px(36.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .border_1()
          .border_color(rgb(palette.border))
          .bg(rgb(palette.background))
          .text_color(rgb(palette.muted))
          .font_weight(FontWeight::BOLD)
          .child(number.to_string()),
      );
    }
    if state.guessed.is_empty() {
      guessed_numbers = guessed_numbers.child(
        div()
          .text_sm()
          .text_color(rgb(palette.muted))
          .child("Your picks land here"),
      );
    }

    let mut number_pad = div().flex().flex_col().items_center().gap_2();
    for start in [0_u8, 4, 8] {
      let mut row = div().flex().gap_2();
      for number in start..=(start + 3).min(10) {
        let guessed = state.guessed.contains(&number);
        let color = if guessed {
          palette.disabled_surface
        } else {
          palette.surface
        };
        let button = div()
          .id(("guess", usize::from(number)))
          .w(px(62.0))
          .h(px(52.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .border_1()
          .border_color(rgb(if guessed { color } else { palette.accent }))
          .bg(rgb(color))
          .text_color(rgb(if guessed {
            palette.disabled_foreground
          } else {
            palette.foreground
          }))
          .text_size(px(26.0))
          .font_weight(FontWeight::BLACK)
          .child(number.to_string());
        let button = if guessed {
          button
        } else {
          button
            .cursor_pointer()
            .active(|style| style.bg(rgb(palette.accent)))
            .on_click(cx.listener(move |this, _, window, cx| {
              window.focus(&this.focus_handle, cx);
              this.guess(number, cx);
            }))
        };
        row = row.child(button);
      }
      number_pad = number_pad.child(row);
    }

    div()
      .flex_1()
      .w_full()
      .flex()
      .flex_col()
      .justify_center()
      .items_center()
      .gap_5()
      .px(px(12.0))
      .bg(rgb(palette.background))
      .child(
        div()
          .w(px(320.0))
          .flex()
          .flex_col()
          .gap_2()
          .p(px(12.0))
          .rounded_md()
          .border_1()
          .border_color(rgb(palette.border))
          .bg(rgb(palette.surface))
          .child(
            div()
              .flex()
              .flex_col()
              .gap_1()
              .child(
                div()
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.accent))
                  .child("TARGETS LEFT"),
              )
              .child(
                div()
                  .text_size(px(48.0))
                  .font_weight(FontWeight::BLACK)
                  .text_color(rgb(palette.foreground))
                  .child(state.remaining.len().to_string()),
              ),
          )
          .child(
            div()
              .text_sm()
              .font_weight(FontWeight::MEDIUM)
              .text_color(rgb(palette.secondary))
              .child(message.clone()),
          )
          .child(
            div()
              .text_sm()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.muted))
              .child("GUESSED NUMBERS"),
          )
          .child(guessed_numbers),
      )
      .child(number_pad)
      .child(
        div()
          .text_sm()
          .text_color(rgb(palette.hint))
          .child("Tap a number to guess, or press 0-10"),
      )
      .into_any_element()
  }

  fn won(&self, attempts: usize, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
    let replay = div()
      .id("replay")
      .w(px(220.0))
      .h(px(52.0))
      .flex()
      .items_center()
      .justify_center()
      .rounded_md()
      .bg(rgb(gui_theme::PRIMARY))
      .text_color(rgb(0xffffff))
      .cursor_pointer()
      .child("Play again")
      .on_click(cx.listener(|this, _, window, cx| {
        this.screen = Screen::Splash { selected: 0 };
        window.focus(&this.focus_handle, cx);
        cx.notify();
      }));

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
          .text_color(rgb(palette.accent))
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
      .child(replay)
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
      Screen::Playing { .. } => self.playing(palette, cx),
      Screen::Won { attempts } => self.won(*attempts, palette, cx),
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
    window.focus(&self.focus_handle, cx);
    cx.notify();
  }

  fn guess(&mut self, number: u8, cx: &mut Context<Self>) {
    let result = if let Screen::Playing { state, .. } = &mut self.screen {
      Some(state.guess(number))
    } else {
      None
    };
    match result {
      Some(GuessResult::OutOfRange) => {
        if let Screen::Playing { message, .. } = &mut self.screen {
          *message = "Enter a number from 0 to 10!".into();
        }
      }
      Some(GuessResult::AlreadyGuessed) => {
        if let Screen::Playing { message, .. } = &mut self.screen {
          *message = format!("You already guessed {number}!");
        }
      }
      Some(GuessResult::Correct { left }) => {
        if let Screen::Playing { message, .. } = &mut self.screen {
          *message = format!("Nice! {left} left.");
        }
      }
      Some(GuessResult::Wrong) => {
        if let Screen::Playing { message, .. } = &mut self.screen {
          *message = "Noooooo. Try again =)".into();
        }
      }
      Some(GuessResult::Won { attempts }) => self.screen = Screen::Won { attempts },
      None => {}
    }
    cx.notify();
  }
}

fn playing_screen(limit: u8) -> Screen {
  Screen::Playing {
    state: GameState::new(limit),
    message: "Guess a number from 0 to 10!".into(),
  }
}

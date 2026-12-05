use crate::game::{GameState, GuessResult, Level, MODES};
use crate::gui_theme;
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
const COIN_ROTATION_FRAMES: u16 = 120;
const COIN_PIXELS: [&str; 7] = [
  "..DDD..", ".DGGGD.", "DGGGGGD", "DGGGLGD", "DGGGLGD", ".DGGGD.", "..DDD..",
];

struct CoinCelebration {
  frame: u16,
}

fn coin_width_scale(frame: u16) -> f32 {
  let angle = f32::from(frame) / f32::from(COIN_ROTATION_FRAMES) * std::f32::consts::TAU;
  0.16 + 0.84 * angle.cos().abs()
}

enum Screen {
  Difficulty,
  Playing {
    state: GameState,
    current: u8,
    message: String,
  },
  Won {
    attempts: usize,
  },
}

pub struct MobileGuessGame {
  screen: Screen,
  title_art: String,
  tick: u64,
  celebration: Option<CoinCelebration>,
  theme_override: bool,
}

impl MobileGuessGame {
  pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
    #[cfg(target_os = "android")]
    {
      let dark = Theme::global(cx).is_dark();
      if let Some(window) =
        gpui_mobile::android::jni::platform().and_then(|platform| platform.primary_window())
      {
        window.set_appearance(if dark {
          gpui_mobile::android::window::WindowAppearance::Dark
        } else {
          gpui_mobile::android::window::WindowAppearance::Light
        });
      }
    }

    let this = Self {
      screen: Screen::Difficulty,
      title_art: TITLE_ART.replace('█', "#"),
      tick: 0,
      celebration: None,
      theme_override: false,
    };
    #[cfg(target_os = "ios")]
    log::info!(
      target: "startup",
      "bounds={:?} viewport={:?} scale={}",
      window.bounds(),
      window.viewport_size(),
      window.scale_factor()
    );
    cx.observe_window_appearance(window, |this, window, cx| {
      if !this.theme_override {
        Theme::sync_system_appearance(Some(window), cx);
        cx.notify();
      }
    })
    .detach();
    this
  }

  fn start_game(&mut self, level: Level, cx: &mut Context<Self>) {
    self.screen = Screen::Playing {
      state: GameState::new(level),
      current: level.min(),
      message: "Guess a number!".into(),
    };
    self.celebration = None;
    cx.notify();
  }

  fn adjust_current(&mut self, delta: i32, cx: &mut Context<Self>) {
    if let Screen::Playing { state, current, .. } = &mut self.screen {
      let value = (*current as i32 + delta).clamp(state.min as i32, state.max as i32) as u8;
      *current = value;
    }
    cx.notify();
  }

  fn submit_guess(&mut self, cx: &mut Context<Self>) {
    if let Screen::Playing { current, .. } = &self.screen {
      let number = *current;
      self.guess(number, cx);
    }
  }

  fn guess(&mut self, number: u8, cx: &mut Context<Self>) {
    let mut won = None;
    self.celebration = None;
    if let Screen::Playing { state, message, .. } = &mut self.screen {
      match state.guess(number) {
        GuessResult::OutOfRange => *message = "Enter a number in range!".into(),
        GuessResult::TooHigh => *message = "Too high!".into(),
        GuessResult::TooLow => *message = "Too low!".into(),
        GuessResult::Won { attempts } => won = Some(attempts),
      }
    }
    if let Some(attempts) = won {
      self.screen = Screen::Won { attempts };
      if !cx.reduce_motion() {
        self.celebration = Some(CoinCelebration { frame: 0 });
      }
    }
    cx.notify();
  }

  fn coin_overlay(frame: u16, dark: bool) -> impl IntoElement {
    let angle = f32::from(frame) / f32::from(COIN_ROTATION_FRAMES) * std::f32::consts::TAU;
    let progress = f32::from(frame) / f32::from(COIN_ROTATION_FRAMES);
    let fade = (progress / 0.12)
      .clamp(0.0, 1.0)
      .min(((1.0 - progress) / 0.12).clamp(0.0, 1.0));
    let entrance = (progress / 0.22).clamp(0.0, 1.0);
    let eased_entrance = 1.0 - (1.0 - entrance).powi(3);
    let pop_scale = 0.7
      + 0.3 * eased_entrance
      + 0.14 * (1.0 - entrance) * (entrance * std::f32::consts::PI).sin().max(0.0);
    let width_scale = coin_width_scale(frame);
    let mut coin = div().flex().flex_col().items_center();
    for row in COIN_PIXELS {
      let mut pixels = div().flex();
      for pixel in row.chars() {
        let cell = div()
          .w(px(14.0 * pop_scale * width_scale))
          .h(px(14.0 * pop_scale));
        pixels = pixels.child(match pixel {
          'D' => cell.bg(rgb(0xb45309)),
          'G' => cell.bg(rgb(0xf59e0b)),
          'L' => cell.bg(rgb(0xfef3c7)),
          _ => cell,
        });
      }

      coin = coin.child(pixels);
    }

    let mut effect = div()
      .relative()
      .w(px(260.0))
      .h(px(260.0))
      .flex()
      .items_center()
      .justify_center();
    for (index, (top, left, width, height)) in [
      (14.0, 125.0, 10.0, 24.0),
      (46.0, 50.0, 10.0, 26.0),
      (125.0, 14.0, 24.0, 10.0),
      (188.0, 50.0, 10.0, 26.0),
      (222.0, 125.0, 24.0, 10.0),
      (188.0, 200.0, 10.0, 26.0),
      (125.0, 222.0, 24.0, 10.0),
      (46.0, 200.0, 10.0, 26.0),
    ]
    .into_iter()
    .enumerate()
    {
      let pulse = 0.5 + 0.5 * (angle * 2.0 + index as f32 * 0.75).sin();
      effect = effect.child(
        div()
          .absolute()
          .top(px(top))
          .left(px(left))
          .w(px(width * (0.8 + pulse * 0.4)))
          .h(px(height * (0.8 + pulse * 0.4)))
          .bg(rgb(if dark { 0xfbbf24 } else { 0xd97706 }))
          .opacity(0.15 + pulse * 0.85),
      );
    }
    div()
      .absolute()
      .top(px(0.0))
      .left(px(0.0))
      .w_full()
      .h_full()
      .flex()
      .items_center()
      .justify_center()
      .child(
        div()
          .absolute()
          .top(px(0.0))
          .left(px(0.0))
          .w_full()
          .h_full()
          .bg(rgb(if dark { 0x090a10 } else { 0x252044 }))
          .opacity(0.78 * fade),
      )
      .child(effect.child(coin))
  }
}

impl Render for MobileGuessGame {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    if matches!(self.screen, Screen::Difficulty) && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        this.tick = this.tick.wrapping_add(1);
        cx.notify();
      });
    }
    if self.celebration.is_some() && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        let finished = if let Some(celebration) = &mut this.celebration {
          celebration.frame = celebration.frame.saturating_add(1);
          celebration.frame >= COIN_ROTATION_FRAMES
        } else {
          false
        };
        if finished {
          this.celebration = None;
        }
        cx.notify();
      });
    }

    let dark = Theme::global(cx).is_dark();
    let palette = gui_theme::GuiPalette::new(dark);
    #[cfg(target_os = "android")]
    gpui_mobile::set_system_chrome(&gpui_mobile::SystemChromeStyle {
      status_bar_color: Some(palette.background),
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
          let color = gui_theme::title_wave_color(dark, wave);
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
        for (index, mode) in MODES.iter().enumerate() {
          let level = mode.level;
          let button = div()
            .id(("mode", index))
            .w(px(220.0))
            .h(px(52.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .bg(rgb(gui_theme::PRIMARY))
            .text_color(rgb(0xffffff))
            .cursor_pointer()
            .child(format!("{}", mode.name))
            .on_click(cx.listener(move |this, _, _, cx| this.start_game(level, cx)));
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
              .font_family("DejaVu Sans Mono")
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
      Screen::Playing {
        state,
        current,
        message,
      } => {
        let accent = palette.accent;
        let panel = palette.surface;
        let muted = palette.muted;
        let mut guessed_numbers = div().flex().flex_wrap().gap_2();
        for number in &state.guesses {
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
              .bg(rgb(if dark { 0x303142 } else { 0xf3f1fa }))
              .text_color(rgb(palette.accent))
              .font_weight(FontWeight::BOLD)
              .child(number.to_string()),
          );
        }
        if state.guesses.is_empty() {
          guessed_numbers = guessed_numbers.child(
            div()
              .text_sm()
              .text_color(rgb(muted))
              .child("Your picks land here"),
          );
        }

        let remaining = div()
          .flex()
          .items_center()
          .justify_between()
          .px(px(8.0))
          .py(px(4.0))
          .child(
            div()
              .flex()
              .flex_col()
              .gap_1()
              .child(
                div()
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(accent))
                  .child("ATTEMPTS"),
              )
              .child(
                div()
                  .text_size(px(48.0))
                  .font_weight(FontWeight::BLACK)
                  .text_color(rgb(palette.foreground))
                  .child(state.attempts.to_string()),
              ),
          );
        let game_panel = div()
          .w_full()
          .flex()
          .flex_col()
          .gap_2()
          .p(px(12.0))
          .rounded_md()
          .border_1()
          .border_color(rgb(palette.border))
          .bg(rgb(panel))
          .child(remaining)
          .child(
            div()
              .text_sm()
              .font_weight(FontWeight::MEDIUM)
              .text_color(rgb(if message.starts_with("Too") {
                if dark { 0xfca5a5 } else { 0xb91c1c }
              } else {
                muted
              }))
              .child(message.clone()),
          )
          .child(
            div()
              .text_sm()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(muted))
              .child("GUESSED NUMBERS"),
          )
          .child(guessed_numbers);

        let minus = div()
          .id("minus")
          .w(px(52.0))
          .h(px(52.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .border_1()
          .border_color(rgb(palette.accent))
          .bg(rgb(palette.surface))
          .text_color(rgb(palette.foreground))
          .text_size(px(26.0))
          .font_weight(FontWeight::BLACK)
          .cursor_pointer()
          .active(|style| style.bg(rgb(palette.accent)))
          .child("−")
          .on_click(cx.listener(|this, _, _, cx| this.adjust_current(-1, cx)));

        let current_display = div()
          .w(px(80.0))
          .h(px(52.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .border_1()
          .border_color(rgb(palette.border))
          .bg(rgb(palette.background))
          .text_color(rgb(palette.accent))
          .text_size(px(26.0))
          .font_weight(FontWeight::BLACK)
          .child(current.to_string());

        let plus = div()
          .id("plus")
          .w(px(52.0))
          .h(px(52.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .border_1()
          .border_color(rgb(palette.accent))
          .bg(rgb(palette.surface))
          .text_color(rgb(palette.foreground))
          .text_size(px(26.0))
          .font_weight(FontWeight::BLACK)
          .cursor_pointer()
          .active(|style| style.bg(rgb(palette.accent)))
          .child("+")
          .on_click(cx.listener(|this, _, _, cx| this.adjust_current(1, cx)));

        let guess_button = div()
          .id("guess")
          .w(px(120.0))
          .h(px(52.0))
          .flex()
          .items_center()
          .justify_center()
          .rounded_md()
          .bg(rgb(gui_theme::PRIMARY))
          .text_color(rgb(0xffffff))
          .text_size(px(20.0))
          .font_weight(FontWeight::BOLD)
          .cursor_pointer()
          .child("Guess")
          .on_click(cx.listener(|this, _, _, cx| this.submit_guess(cx)));

        let stepper = div()
          .flex()
          .items_center()
          .gap_3()
          .child(minus)
          .child(current_display)
          .child(plus)
          .child(guess_button);

        div()
          .w_full()
          .h_full()
          .flex()
          .flex_col()
          .items_center()
          .justify_center()
          .gap_6()
          .px(px(12.0))
          .py(px(8.0))
          .child(game_panel)
          .child(stepper)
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
          .bg(rgb(gui_theme::PRIMARY))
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
      .absolute()
      .top(px(80.0))
      .right(px(0.0))
      .bottom(px(0.0))
      .left(px(0.0))
      .flex()
      .flex_col()
      .items_center()
      .justify_center()
      .gap_6()
      .child(content);

    let header = div()
      .absolute()
      .top(px(0.0))
      .right(px(0.0))
      .left(px(0.0))
      .h(px(80.0))
      .flex()
      .items_end()
      .justify_end()
      .p(px(8.0))
      .child(theme_button);

    let mut app = div()
      .relative()
      .size_full()
      .bg(rgb(palette.background))
      .text_color(rgb(palette.foreground))
      .child(header)
      .child(content_area);
    if let Some(celebration) = &self.celebration {
      app = app.child(Self::coin_overlay(celebration.frame, dark));
    }
    app
  }
}

#[cfg(test)]
mod tests {
  use super::{COIN_PIXELS, coin_width_scale};

  #[cfg(feature = "test-support")]
  #[gpui::test]
  fn difficulty_screen_lays_out_its_controls(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;

    cx.update(|cx| {
      gpui_kit::init(cx);
      gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
    });

    let (_root, cx) = cx.add_window_view(|window, cx| {
      let content = cx.new(|cx| super::MobileGuessGame::new(window, cx));
      gpui_kit::component::Root::new(content, window, cx)
    });

    cx.update(|window, cx| {
      let _ = window.draw(cx);
      let quads = window.painted_quads();
      let mode_button_color: gpui::Hsla = gpui::rgb(crate::gui_theme::PRIMARY).into();
      let mode_quads: Vec<_> = quads
        .iter()
        .filter(|quad| quad.background.as_solid() == Some(mode_button_color))
        .collect();
      eprintln!(
        "viewport={:?} quads={} mode_quads={}",
        window.viewport_size(),
        quads.len(),
        mode_quads.len()
      );
      for quad in &mode_quads {
        eprintln!("  mode quad {:?}", quad.bounds);
      }
      assert!(
        mode_quads
          .iter()
          .any(|quad| quad.bounds.size.width.0 > 0.0 && quad.bounds.size.height.0 > 0.0),
        "difficulty mode buttons were not laid out: {mode_quads:?}"
      );
    });
  }

  #[test]
  fn coin_sprite_is_seven_by_seven() {
    assert_eq!(COIN_PIXELS.len(), 7);
    assert!(COIN_PIXELS.iter().all(|row| row.chars().count() == 7));
  }

  #[test]
  fn coin_width_compresses_and_expands_during_rotation() {
    assert!((coin_width_scale(0) - 1.0).abs() < 0.001);
    assert!(coin_width_scale(30) < 0.17);
    assert!((coin_width_scale(60) - 1.0).abs() < 0.001);
    assert!((coin_width_scale(120) - 1.0).abs() < 0.001);
  }
}

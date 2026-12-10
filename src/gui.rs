use crate::game::{GameState, GuessDirection, Level, MODES};
#[path = "gui_theme.rs"]
mod gui_theme;
use gpui_kit::{
  component::{
    TitleBar,
    theme::{Theme, ThemeMode},
  },
  *,
};
use gui_theme::{GuiPalette, accent_soft, border_strong, border_subtle, with_alpha};

const MONO_FONT: &str = if cfg!(target_os = "macos") {
  "Menlo"
} else {
  "monospace"
};

actions!(guess_game, [SwitchWinButton, QuitGame]);

fn key_bindings() -> [KeyBinding; 4] {
  let quit_key: &'static str = if cfg!(target_os = "macos") {
    "cmd-q"
  } else {
    "ctrl-q"
  };
  [
    KeyBinding::new("tab", SwitchWinButton, Some("GuessGameWin")),
    KeyBinding::new("shift-tab", SwitchWinButton, Some("GuessGameWin")),
    KeyBinding::new(quit_key, QuitGame, Some("GuessGame")),
    KeyBinding::new(quit_key, QuitGame, Some("GuessGameWin")),
  ]
}

enum Screen {
  Menu { selected: usize },
  Playing { level: Level, state: GameState },
}

pub struct GuessGameApp {
  screen: Screen,
  focus_handle: FocusHandle,
  tick: u64,
  win_selected: usize,
  confirm_quit: bool,
}

impl GuessGameApp {
  pub fn new(initial_level: Option<Level>, window: &mut Window, cx: &mut Context<Self>) -> Self {
    cx.bind_keys(key_bindings());
    let screen = match initial_level {
      Some(level) => playing_screen(level),
      None => Screen::Menu { selected: 0 },
    };
    let focus_handle = cx.focus_handle();
    window.focus(&focus_handle, cx);

    Self {
      screen,
      focus_handle,
      tick: 0,
      win_selected: 0,
      confirm_quit: false,
    }
  }

  fn start_game(&mut self, level: Level, window: &mut Window, cx: &mut Context<Self>) {
    self.screen = playing_screen(level);
    self.win_selected = 0;
    window.focus(&self.focus_handle, cx);
    cx.notify();
  }

  fn show_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    self.screen = Screen::Menu { selected: 0 };
    window.focus(&self.focus_handle, cx);
    cx.notify();
  }

  fn guess(&mut self, number: u8, cx: &mut Context<Self>) {
    let Screen::Playing { state, .. } = &mut self.screen else {
      return;
    };
    if state.won() || state.lost() {
      return;
    }
    if state.max <= 10 && state.guesses.contains(&number) {
      return;
    }

    state.guess(number);
    cx.notify();
  }

  fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    let key = event.keystroke.key.as_str();

    if self.confirm_quit {
      match key {
        "escape" => {
          self.confirm_quit = false;
          cx.notify();
        }
        "enter" => cx.quit(),
        _ => {}
      }
      return;
    }

    if key == "escape" {
      if matches!(self.screen, Screen::Playing { .. }) {
        self.show_menu(window, cx);
        return;
      }
      self.confirm_quit = true;
      cx.notify();
      return;
    }

    match &mut self.screen {
      Screen::Menu { selected } => match key {
        "1" => self.start_game(Level::Easy, window, cx),
        "2" => self.start_game(Level::Medium, window, cx),
        "3" => self.start_game(Level::Hard, window, cx),
        "4" => self.start_game(Level::Extreme, window, cx),
        "up" | "k" => {
          *selected = selected.saturating_sub(1);
          cx.notify();
        }
        "down" | "j" => {
          *selected = (*selected + 1).min(MODES.len() - 1);
          cx.notify();
        }
        "enter" => {
          let level = MODES[*selected].level;
          self.start_game(level, window, cx);
        }
        _ => {}
      },
      Screen::Playing { level, state, .. } => {
        if state.won() || state.lost() {
          match key {
            "enter" => {
              let level = *level;
              if self.win_selected == 0 {
                self.start_game(level, window, cx);
              } else {
                self.show_menu(window, cx);
              }
            }
            "y" => {
              let level = *level;
              self.start_game(level, window, cx);
            }
            "n" => cx.quit(),
            _ => {}
          }
        } else if state.max <= 10 {
          if let Some(n) = key_to_easy_number(key) {
            self.guess(n, cx);
          }
        }
      }
    }
  }

  fn render_title_bar(&self, palette: GuiPalette, dark: bool, cx: &mut Context<Self>) -> TitleBar {
    let in_game = matches!(self.screen, Screen::Playing { .. });
    let mut actions = div().flex().items_center().gap(px(6.0)).flex_shrink_0();

    if in_game {
      actions = actions.child(
        div()
          .id("menu-btn")
          .px(px(10.0))
          .py(px(3.0))
          .rounded_full()
          .border_1()
          .border_color(rgba(border_strong(palette.accent)))
          .text_xs()
          .font_weight(FontWeight::SEMIBOLD)
          .whitespace_nowrap()
          .cursor_pointer()
          .hover(|s| s.bg(rgba(accent_soft(palette.accent))))
          .child("Difficulty")
          .on_click(cx.listener(|this, _, window, cx| {
            this.show_menu(window, cx);
          })),
      );
    }

    actions = actions.child(
      div()
        .id("theme-btn")
        .px(px(10.0))
        .py(px(3.0))
        .rounded_full()
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(accent_soft(palette.accent))))
        .child(if dark {
          "☀ Arctic Sonar"
        } else {
          "☾ Deep Abyss"
        })
        .on_click(cx.listener(|_, _, _, cx| {
          let mode = if Theme::global(cx).is_dark() {
            ThemeMode::Light
          } else {
            ThemeMode::Dark
          };
          Theme::change(mode, None, cx);
          cx.notify();
        })),
    );

    TitleBar::new()
      .bg(rgb(palette.surface_elevated))
      .border_color(rgba(border_subtle(palette.accent)))
      .text_color(rgb(palette.foreground))
      .child(
        div()
          .flex()
          .items_center()
          .gap(px(8.0))
          .child(
            div()
              .w(px(9.0))
              .h(px(9.0))
              .rounded_full()
              .flex_shrink_0()
              .bg(rgb(palette.accent)),
          )
          .child(
            div()
              .font_family(MONO_FONT)
              .font_weight(FontWeight::EXTRA_BOLD)
              .text_sm()
              .whitespace_nowrap()
              .child("THERMAL SONAR"),
          ),
      )
      .child(actions)
  }

  fn render_menu(
    &self,
    palette: GuiPalette,
    selected: usize,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let sweep_angle = (self.tick as f32 * 0.025) % std::f32::consts::TAU;
    let stroke_color: Hsla = rgba(with_alpha(palette.accent, 0x38)).into();
    let sweep_color: Hsla = rgba(with_alpha(palette.accent, 0x24)).into();

    let radar_bg = canvas(
      |_, _, _| {},
      move |bounds, _, window, _| {
        let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
        let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
        let max_r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.46;
        if max_r <= 0.0 {
          return;
        }

        for scale in [0.35_f32, 0.68, 1.0] {
          paint_circle_stroke(window, cx, cy, max_r * scale, 1.0, stroke_color);
        }

        let mut cross = PathBuilder::stroke(px(1.0));
        cross.move_to(point(bounds.origin.x, px(cy)));
        cross.line_to(point(bounds.origin.x + bounds.size.width, px(cy)));
        cross.move_to(point(px(cx), bounds.origin.y));
        cross.line_to(point(px(cx), bounds.origin.y + bounds.size.height));
        if let Ok(path) = cross.build() {
          window.paint_path(path, stroke_color);
        }

        let mut sweep = PathBuilder::fill();
        sweep.move_to(point(px(cx), px(cy)));
        let steps = 18;
        for i in 0..=steps {
          let a = sweep_angle + (i as f32 / steps as f32) * 0.65;
          sweep.line_to(point(px(cx + max_r * a.cos()), px(cy + max_r * a.sin())));
        }
        sweep.close();
        if let Ok(path) = sweep.build() {
          window.paint_path(path, sweep_color);
        }
      },
    )
    .size_full()
    .absolute()
    .top_0()
    .left_0();

    let mut cards = div().w_full().flex().flex_col().gap(px(11.0));
    for (index, mode) in MODES.iter().enumerate() {
      let badge = mode.level.difficulty_meta();
      let is_selected = index == selected;
      let level = mode.level;
      let extreme = matches!(level, Level::Extreme);

      cards = cards.child(
        div()
          .id(("diff-card", index))
          .w_full()
          .px(px(18.0))
          .py(px(14.0))
          .rounded(px(16.0))
          .border_1()
          .border_color(if extreme {
            rgb(palette.hot)
          } else if is_selected {
            rgb(palette.accent)
          } else {
            rgba(border_strong(palette.accent))
          })
          .bg(if extreme {
            rgba(with_alpha(palette.hot, 0x1C))
          } else if is_selected {
            rgba(accent_soft(palette.accent))
          } else {
            rgb(palette.surface_elevated)
          })
          .cursor_pointer()
          .hover(|s| {
            if extreme {
              s.border_color(rgb(palette.hot))
                .bg(rgba(with_alpha(palette.hot, 0x2A)))
            } else {
              s.border_color(rgb(palette.accent))
                .bg(rgba(accent_soft(palette.accent)))
            }
          })
          .flex()
          .flex_col()
          .gap(px(4.0))
          .child(
            div()
              .flex()
              .items_center()
              .justify_between()
              .child(
                div()
                  .text_base()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.foreground))
                  .child(mode.name),
              )
              .child(
                div()
                  .px(px(10.0))
                  .py(px(2.0))
                  .rounded_full()
                  .bg(rgba(accent_soft(palette.accent)))
                  .font_family(MONO_FONT)
                  .font_weight(FontWeight::BOLD)
                  .text_xs()
                  .text_color(rgb(if extreme { palette.hot } else { palette.accent }))
                  .child(badge),
              ),
          )
          .on_click(cx.listener(move |this, _, window, cx| {
            this.start_game(level, window, cx);
          })),
      );
    }

    let content = div()
      .relative()
      .w_full()
      .max_w(px(420.0))
      .flex()
      .flex_col()
      .items_center()
      .child(
        div()
          .font_family(MONO_FONT)
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_size(px(44.0))
          .line_height(px(44.0))
          .text_color(rgb(palette.foreground))
          .child("GUESS"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_size(px(44.0))
          .line_height(px(44.0))
          .text_color(rgb(palette.accent))
          .mb(px(10.0))
          .child("GAME"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .text_color(rgb(palette.muted))
          .mb(px(22.0))
          .child("ACOUSTIC CANDIDATE LOCATOR"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.accent))
          .mb(px(14.0))
          .child("— SELECT SECTOR DENSITY —"),
      )
      .child(cards);

    div()
      .relative()
      .flex_1()
      .w_full()
      .overflow_hidden()
      .bg(rgb(palette.background))
      .flex()
      .items_center()
      .justify_center()
      .px(px(20.0))
      .py(px(24.0))
      .child(radar_bg)
      .child(content)
      .into_any_element()
  }

  fn render_playing(
    &self,
    palette: GuiPalette,
    level: Level,
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let proximity = state.proximity();
    let prox_color = palette.proximity_color(proximity);
    let last_dir = state.last_direction();
    let is_low_active = last_dir == Some(GuessDirection::Low);
    let is_high_active = last_dir == Some(GuessDirection::High);

    let mode_pill = div().w_full().flex().justify_center().child(
      div()
        .px(px(12.0))
        .py(px(3.0))
        .rounded_full()
        .bg(rgba(accent_soft(palette.accent)))
        .border_1()
        .border_color(rgba(border_subtle(palette.accent)))
        .font_family(MONO_FONT)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.accent))
        .child(level.pill_label()),
    );

    let dir_low = div()
      .w(px(64.0))
      .flex()
      .flex_col()
      .items_center()
      .gap(px(4.0))
      .opacity(if is_low_active { 1.0 } else { 0.3 })
      .text_color(rgb(if is_low_active {
        palette.accent
      } else {
        palette.muted
      }))
      .child(div().text_lg().font_weight(FontWeight::BOLD).child("▲"))
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .whitespace_nowrap()
          .child("TOO LOW"),
      );

    let dir_high = div()
      .w(px(64.0))
      .flex()
      .flex_col()
      .items_center()
      .gap(px(4.0))
      .opacity(if is_high_active { 1.0 } else { 0.3 })
      .text_color(rgb(if is_high_active {
        palette.accent
      } else {
        palette.muted
      }))
      .child(div().text_lg().font_weight(FontWeight::BOLD).child("▼"))
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .whitespace_nowrap()
          .child("TOO HIGH"),
      );

    let pulse_ring = div()
      .w(px(206.0))
      .h(px(206.0))
      .rounded_full()
      .border_3()
      .border_color(rgb(prox_color))
      .bg(rgb(palette.surface_elevated))
      .flex()
      .flex_col()
      .items_center()
      .justify_center()
      .relative()
      .child(
        div()
          .absolute()
          .top(px(7.0))
          .right(px(7.0))
          .bottom(px(7.0))
          .left(px(7.0))
          .rounded_full()
          .border_1()
          .border_color(rgba(border_strong(palette.accent))),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_size(px(10.0))
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.muted))
          .child("GUESSES"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_size(px(28.0))
          .line_height(px(34.0))
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_color(rgb(palette.foreground))
          .child(format!(
            "{} / {}",
            state.attempts,
            match state.max_attempts {
              Some(m) => m.to_string(),
              None => "∞".to_string(),
            }
          )),
      )
      .child(
        div()
          .w_2_3()
          .h(px(1.0))
          .my(px(6.0))
          .bg(rgba(border_strong(palette.accent))),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_size(px(10.0))
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.muted))
          .child("RANGE"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_base()
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_color(rgb(palette.accent))
          .child(format!("{} – {}", state.min_bound, state.max_bound)),
      )
      .child(
        div()
          .mt(px(6.0))
          .px(px(9.0))
          .py(px(2.0))
          .rounded_full()
          .bg(rgba(with_alpha(prox_color, 0x29)))
          .font_family(MONO_FONT)
          .text_size(px(10.0))
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_color(rgb(prox_color))
          .child(proximity.label()),
      );

    let proximity_zone = div()
      .w_full()
      .flex()
      .items_center()
      .justify_center()
      .gap(px(20.0))
      .child(dir_low)
      .child(pulse_ring)
      .child(dir_high);

    let numberline_card = self.render_numberline(palette, state);
    let candidates_panel = self.render_candidates_panel(palette, state, cx);

    let mut page = div()
      .relative()
      .flex_1()
      .w_full()
      .bg(rgb(palette.background))
      .child(
        div()
          .id("playing-scroll")
          .size_full()
          .overflow_y_scroll()
          .flex()
          .flex_col()
          .items_center()
          .px(px(20.0))
          .py(px(16.0))
          .child(
            div()
              .w_full()
              .max_w(px(660.0))
              .flex()
              .flex_col()
              .gap(px(14.0))
              .child(mode_pill)
              .child(proximity_zone)
              .child(numberline_card)
              .child(candidates_panel),
          ),
      );

    if state.won() {
      page = page.child(self.render_win_modal(palette, level, state, cx));
    }
    if state.lost() {
      page = page.child(self.render_loss_modal(palette, level, state, cx));
    }

    page.into_any_element()
  }

  fn render_numberline(&self, palette: GuiPalette, state: &GameState) -> AnyElement {
    let min_b = state.min_bound;
    let max_b = state.max_bound;
    let max_val = state.max;
    let denom = f32::from(max_val.saturating_sub(1).max(1));
    let left_frac = f32::from(min_b.saturating_sub(1)) / denom;
    let right_frac = f32::from(max_b.saturating_sub(1)) / denom;

    let dots: Vec<(f32, u32, bool)> = state
      .guesses
      .iter()
      .rev()
      .map(|&g| {
        let pos = f32::from(g.saturating_sub(1)) / denom;
        let dir = state.direction_of(g);
        let color = match dir {
          GuessDirection::Low => palette.cold,
          GuessDirection::High => palette.warm,
          GuessDirection::Win => palette.win,
        };
        (pos, color, dir == GuessDirection::Win)
      })
      .collect();

    let track_bg: Hsla = rgba(with_alpha(palette.muted, 0x2E)).into();
    let win_fill: Hsla = rgba(accent_soft(palette.accent)).into();
    let win_border: Hsla = rgb(palette.accent).into();
    let surface_ring: Hsla = rgb(palette.surface).into();

    let track = canvas(
      |_, _, _| {},
      move |bounds, _, window, _| {
        let h = bounds.size.height;
        let r = h * 0.5;
        window.paint_quad(fill(bounds, track_bg).corner_radii(r));

        let ox = f32::from(bounds.origin.x);
        let oy = f32::from(bounds.origin.y);
        let bw = f32::from(bounds.size.width);
        let bh = f32::from(h);

        let x0 = ox + left_frac * bw;
        let x1 = ox + right_frac * bw;
        let active_w = (x1 - x0).max(bw * 0.02).min(bw);
        let active_bounds = Bounds {
          origin: point(px(x0), bounds.origin.y),
          size: size(px(active_w), h),
        };
        window.paint_quad(quad(
          active_bounds,
          r,
          win_fill,
          Edges::all(px(1.0)),
          win_border,
          BorderStyle::Solid,
        ));

        let cy = oy + bh * 0.5;
        for &(pos, color_hex, is_win) in &dots {
          let cx = ox + pos * bw;
          let d = if is_win { 13.0 } else { 10.0 };
          let dot_bounds = Bounds {
            origin: point(px(cx - d * 0.5), px(cy - d * 0.5)),
            size: size(px(d), px(d)),
          };
          window.paint_quad(quad(
            dot_bounds,
            px(d * 0.5),
            rgb(color_hex),
            Edges::all(px(2.0)),
            surface_ring,
            BorderStyle::Solid,
          ));
        }
      },
    )
    .w_full()
    .h(px(11.0));

    let mut chips = div()
      .w_full()
      .min_h(px(24.0))
      .flex()
      .flex_wrap()
      .items_center()
      .gap(px(6.0));
    if state.guesses.is_empty() {
      chips = chips.child(
        div()
          .text_xs()
          .text_color(rgb(palette.muted))
          .child("Your picks land here"),
      );
    } else {
      for &g in state.guesses.iter().rev() {
        let dir = state.direction_of(g);
        let (arrow, color, is_win) = match dir {
          GuessDirection::Low => ("▲", palette.cold, false),
          GuessDirection::High => ("▼", palette.warm, false),
          GuessDirection::Win => ("★", palette.win, true),
        };
        chips = chips.child(
          div()
            .px(px(8.0))
            .py(px(2.0))
            .rounded_full()
            .border_1()
            .border_color(if is_win {
              rgb(palette.win).into()
            } else {
              rgba(border_strong(palette.accent))
            })
            .bg(rgb(palette.surface))
            .font_family(MONO_FONT)
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(color))
            .child(format!("{g} {arrow}")),
        );
      }
    }

    div()
      .w_full()
      .rounded(px(16.0))
      .bg(rgb(palette.surface_elevated))
      .border_1()
      .border_color(rgba(border_subtle(palette.accent)))
      .px(px(15.0))
      .py(px(12.0))
      .flex()
      .flex_col()
      .gap(px(9.0))
      .child(
        div()
          .w_full()
          .flex()
          .items_center()
          .justify_between()
          .font_family(MONO_FONT)
          .text_xs()
          .child(
            div()
              .flex()
              .items_center()
              .gap(px(4.0))
              .child(div().text_color(rgb(palette.muted)).child("ACTIVE RANGE:"))
              .child(
                div()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.accent))
                  .child(format!("{min_b} – {max_b}")),
              ),
          )
          .child(
            div()
              .text_color(rgb(palette.muted))
              .child(format!("{}% NARROWED", state.narrowed_pct())),
          ),
      )
      .child(
        div()
          .w_full()
          .flex()
          .flex_col()
          .gap(px(5.0))
          .child(track)
          .child(
            div()
              .w_full()
              .flex()
              .justify_between()
              .font_family(MONO_FONT)
              .text_size(px(11.0))
              .text_color(rgb(palette.muted))
              .child("1")
              .child(max_val.div_ceil(2).to_string())
              .child(max_val.to_string()),
          ),
      )
      .child(chips)
      .into_any_element()
  }

  fn render_candidates_panel(
    &self,
    palette: GuiPalette,
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let buttons = state.current_buttons();
    let label = if state.max <= 10 {
      "OPTIONS (1 – 10)".to_string()
    } else {
      format!("{} RANDOM OPTIONS IN 1 – {}", buttons.len(), state.max)
    };

    let won = state.won();
    let lost = state.lost();
    let over = won || lost;
    let mut grid = div().w_full().grid().grid_cols(5).gap(px(8.0));
    for &number in buttons {
      let is_winner = won && number == state.secret;
      let is_revealed = lost && number == state.secret;
      let disabled = over || (state.max <= 10 && state.guesses.contains(&number));
      let btn = div()
        .id(("cand", usize::from(number)))
        .h(px(46.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_winner {
          rgb(palette.win).into()
        } else if is_revealed {
          rgb(palette.hot)
        } else {
          rgba(border_strong(palette.accent))
        })
        .bg(if is_winner {
          rgba(with_alpha(palette.win, 0x2E))
        } else if is_revealed {
          rgba(with_alpha(palette.hot, 0x2E))
        } else {
          rgb(palette.surface).into()
        })
        .flex()
        .items_center()
        .justify_center()
        .font_family(MONO_FONT)
        .text_base()
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(rgb(if is_winner {
          palette.win
        } else if is_revealed {
          palette.hot
        } else {
          palette.foreground
        }))
        .child(number.to_string());

      let btn = if is_winner || is_revealed {
        btn
      } else if disabled {
        btn.opacity(0.22).line_through()
      } else {
        btn
          .cursor_pointer()
          .hover(|s| {
            s.border_color(rgb(palette.accent))
              .bg(rgba(accent_soft(palette.accent)))
          })
          .active(|s| s.bg(rgba(accent_soft(palette.accent))))
          .on_click(cx.listener(move |this, _, window, cx| {
            window.focus(&this.focus_handle, cx);
            this.guess(number, cx);
          }))
      };
      grid = grid.child(btn);
    }

    div()
      .w_full()
      .rounded(px(18.0))
      .bg(rgb(palette.surface_elevated))
      .border_1()
      .border_color(rgba(border_subtle(palette.accent)))
      .p(px(14.0))
      .flex()
      .flex_col()
      .gap(px(10.0))
      .child(
        div()
          .w_full()
          .text_center()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.muted))
          .child(label),
      )
      .child(grid)
      .into_any_element()
  }

  fn render_win_modal(
    &self,
    palette: GuiPalette,
    level: Level,
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let unit = if state.attempts == 1 {
      "guess"
    } else {
      "guesses"
    };
    let angle = (self.tick as f32 * 0.03) % std::f32::consts::TAU;
    let win_hex = palette.win;

    let lock_reticle = canvas(
      |_, _, _| {},
      move |bounds, _, window, _| {
        let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
        let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
        let r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5 - 3.0;
        if r <= 0.0 {
          return;
        }

        // Subtle halo
        let halo_bounds = Bounds {
          origin: point(px(cx - r), px(cy - r)),
          size: size(px(r * 2.0), px(r * 2.0)),
        };
        window.paint_quad(fill(halo_bounds, rgba(with_alpha(win_hex, 0x16))).corner_radii(px(r)));

        // Thin precision ring
        paint_circle_stroke(
          window,
          cx,
          cy,
          r,
          1.0,
          rgba(with_alpha(win_hex, 0x45)).into(),
        );

        // Slow rotating lock arc (~75 deg)
        let mut arc = PathBuilder::stroke(px(2.0));
        let steps = 16;
        for i in 0..=steps {
          let a = angle + (i as f32 / steps as f32) * 1.3;
          let p = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
          if i == 0 {
            arc.move_to(p);
          } else {
            arc.line_to(p);
          }
        }
        if let Ok(path) = arc.build() {
          window.paint_path(path, rgb(win_hex));
        }

        // 4 subtle cardinal reticle ticks
        let tick_color: Hsla = rgba(with_alpha(win_hex, 0x70)).into();
        let mut ticks = PathBuilder::stroke(px(1.2));
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
          ticks.move_to(point(px(cx + dx * (r - 5.0)), px(cy + dy * (r - 5.0))));
          ticks.line_to(point(px(cx + dx * (r + 3.0)), px(cy + dy * (r + 3.0))));
        }
        if let Ok(path) = ticks.build() {
          window.paint_path(path, tick_color);
        }
      },
    )
    .size_full()
    .absolute()
    .top_0()
    .left_0();

    div()
      .id("win-modal-overlay")
      .occlude()
      .absolute()
      .top_0()
      .right_0()
      .bottom_0()
      .left_0()
      .bg(rgba(with_alpha(palette.background, 0xCC)))
      .flex()
      .items_center()
      .justify_center()
      .px(px(20.0))
      .child(
        div()
          .relative()
          .w_full()
          .max_w(px(380.0))
          .rounded(px(20.0))
          .bg(rgb(palette.surface))
          .border_1()
          .border_color(rgba(with_alpha(palette.win, 0x88)))
          .p(px(24.0))
          .flex()
          .flex_col()
          .items_center()
          .gap(px(12.0))
          .child(
            div()
              .px(px(12.0))
              .py(px(4.0))
              .rounded_full()
              .bg(rgba(with_alpha(palette.win, 0x1E)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::EXTRA_BOLD)
              .text_color(rgb(palette.win))
              .child("SIGNAL LOCKED"),
          )
          .child(
            div()
              .relative()
              .w(px(96.0))
              .h(px(96.0))
              .flex()
              .items_center()
              .justify_center()
              .child(lock_reticle)
              .child(
                div()
                  .relative()
                  .font_family(MONO_FONT)
                  .text_size(px(40.0))
                  .line_height(px(42.0))
                  .font_weight(FontWeight::EXTRA_BOLD)
                  .text_color(rgb(palette.win))
                  .child(state.secret.to_string()),
              ),
          )
          .child(
            div()
              .text_sm()
              .text_color(rgb(palette.muted))
              .mb(px(4.0))
              .child(format!("Target acquired in {} {unit}.", state.attempts)),
          )
          .child(
            div()
              .w_full()
              .grid()
              .grid_cols(2)
              .gap(px(10.0))
              .child(
                div()
                  .id("play-again-btn")
                  .h(px(44.0))
                  .px(px(14.0))
                  .rounded(px(12.0))
                  .bg(rgb(palette.win))
                  .border_2()
                  .border_color(rgb(if self.win_selected == 0 {
                    palette.foreground
                  } else {
                    palette.win
                  }))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(0x031F14))
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("New Scan")
                  .on_click(cx.listener(move |this, _, window, cx| {
                    this.start_game(level, window, cx);
                  })),
              )
              .child(
                div()
                  .id("win-menu-btn")
                  .h(px(44.0))
                  .px(px(14.0))
                  .rounded(px(12.0))
                  .border_2()
                  .border_color(if self.win_selected == 1 {
                    rgb(palette.accent).into()
                  } else {
                    rgba(border_strong(palette.accent))
                  })
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(palette.foreground))
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .hover(|s| s.border_color(rgb(palette.accent)))
                  .child("Change Difficulty")
                  .on_click(cx.listener(|this, _, window, cx| {
                    this.show_menu(window, cx);
                  })),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_loss_modal(
    &self,
    palette: GuiPalette,
    level: Level,
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let danger = palette.hot;

    div()
      .id("loss-modal-overlay")
      .occlude()
      .absolute()
      .top_0()
      .right_0()
      .bottom_0()
      .left_0()
      .bg(rgba(with_alpha(palette.background, 0xCC)))
      .flex()
      .items_center()
      .justify_center()
      .px(px(20.0))
      .child(
        div()
          .relative()
          .w_full()
          .max_w(px(380.0))
          .rounded(px(20.0))
          .bg(rgb(palette.surface))
          .border_1()
          .border_color(rgba(with_alpha(danger, 0x88)))
          .p(px(24.0))
          .flex()
          .flex_col()
          .items_center()
          .gap(px(12.0))
          .child(
            div()
              .px(px(12.0))
              .py(px(4.0))
              .rounded_full()
              .bg(rgba(with_alpha(danger, 0x1E)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::EXTRA_BOLD)
              .text_color(rgb(danger))
              .child("SIGNAL LOST"),
          )
          .child(
            div()
              .relative()
              .w(px(96.0))
              .h(px(96.0))
              .flex()
              .items_center()
              .justify_center()
              .child(
                div()
                  .font_family(MONO_FONT)
                  .text_size(px(40.0))
                  .line_height(px(42.0))
                  .font_weight(FontWeight::EXTRA_BOLD)
                  .text_color(rgb(danger))
                  .child(state.secret.to_string()),
              ),
          )
          .child(
            div()
              .text_sm()
              .text_color(rgb(palette.muted))
              .mb(px(4.0))
              .child(format!("Out of tries — the number was {}.", state.secret)),
          )
          .child(
            div()
              .w_full()
              .grid()
              .grid_cols(2)
              .gap(px(10.0))
              .child(
                div()
                  .id("loss-again-btn")
                  .h(px(44.0))
                  .px(px(14.0))
                  .rounded(px(12.0))
                  .bg(rgb(danger))
                  .border_2()
                  .border_color(rgb(if self.win_selected == 0 {
                    palette.foreground
                  } else {
                    danger
                  }))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(0x2A0510))
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("New Scan")
                  .on_click(cx.listener(move |this, _, window, cx| {
                    this.start_game(level, window, cx);
                  })),
              )
              .child(
                div()
                  .id("loss-menu-btn")
                  .h(px(44.0))
                  .px(px(14.0))
                  .rounded(px(12.0))
                  .border_2()
                  .border_color(if self.win_selected == 1 {
                    rgb(palette.accent)
                  } else {
                    rgba(border_strong(palette.accent))
                  })
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(palette.foreground))
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .hover(|s| s.border_color(rgb(palette.accent)))
                  .child("Change Difficulty")
                  .on_click(cx.listener(|this, _, window, cx| {
                    this.show_menu(window, cx);
                  })),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_quit_modal(&self, palette: GuiPalette, cx: &mut Context<Self>) -> AnyElement {
    div()
      .id("quit-modal-overlay")
      .occlude()
      .absolute()
      .top_0()
      .right_0()
      .bottom_0()
      .left_0()
      .bg(rgba(with_alpha(palette.background, 0xCC)))
      .flex()
      .items_center()
      .justify_center()
      .px(px(20.0))
      .child(
        div()
          .w_full()
          .max_w(px(340.0))
          .rounded(px(20.0))
          .bg(rgb(palette.surface))
          .border_1()
          .border_color(rgba(border_strong(palette.accent)))
          .p(px(22.0))
          .flex()
          .flex_col()
          .gap(px(10.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_base()
              .font_weight(FontWeight::EXTRA_BOLD)
              .text_color(rgb(palette.foreground))
              .child("Quit game?"),
          )
          .child(
            div()
              .text_sm()
              .text_color(rgb(palette.muted))
              .mb(px(6.0))
              .child("Are you sure you want to quit?"),
          )
          .child(
            div()
              .w_full()
              .grid()
              .grid_cols(2)
              .gap(px(10.0))
              .child(
                div()
                  .id("quit-cancel-btn")
                  .h(px(40.0))
                  .px(px(14.0))
                  .rounded(px(12.0))
                  .border_1()
                  .border_color(rgba(border_strong(palette.accent)))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(palette.foreground))
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .hover(|s| s.border_color(rgb(palette.accent)))
                  .child("Cancel")
                  .on_click(cx.listener(|this, _, window, cx| {
                    this.confirm_quit = false;
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                  })),
              )
              .child(
                div()
                  .id("quit-confirm-btn")
                  .h(px(40.0))
                  .px(px(14.0))
                  .rounded(px(12.0))
                  .bg(rgb(palette.hot))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(0xFFFFFF))
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("Quit")
                  .on_click(cx.listener(|_, _, _, cx| cx.quit())),
              ),
          ),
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
    let animate = match &self.screen {
      Screen::Menu { .. } => true,
      Screen::Playing { state, .. } => state.won() || state.lost(),
    };
    if animate && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        this.tick = this.tick.wrapping_add(1);
        cx.notify();
      });
    }

    let dark = Theme::global(cx).is_dark();
    let palette = GuiPalette::new(dark);

    let body = match &self.screen {
      Screen::Menu { selected } => self.render_menu(palette, *selected, cx),
      Screen::Playing { level, state } => self.render_playing(palette, *level, state, cx),
    };

    let win_modal =
      !self.confirm_quit && matches!(&self.screen, Screen::Playing { state, .. } if state.won());
    let mut root = div()
      .relative()
      .key_context(if win_modal {
        "GuessGameWin"
      } else {
        "GuessGame"
      })
      .track_focus(&self.focus_handle)
      .on_action(cx.listener(|this, _: &SwitchWinButton, _, cx| {
        this.win_selected = 1 - this.win_selected;
        cx.notify();
      }))
      .on_action(cx.listener(|this, _: &QuitGame, _, cx| {
        this.confirm_quit = true;
        cx.notify();
      }))
      .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
        this.handle_key(event, window, cx);
      }))
      .flex()
      .flex_col()
      .size_full()
      .bg(rgb(palette.background))
      .child(self.render_title_bar(palette, dark, cx))
      .child(body);

    if self.confirm_quit {
      root = root.child(self.render_quit_modal(palette, cx));
    }

    root
  }
}

fn playing_screen(level: Level) -> Screen {
  let state = GameState::new(level);
  Screen::Playing { level, state }
}

fn key_to_easy_number(key: &str) -> Option<u8> {
  match key {
    "1" => Some(1),
    "2" => Some(2),
    "3" => Some(3),
    "4" => Some(4),
    "5" => Some(5),
    "6" => Some(6),
    "7" => Some(7),
    "8" => Some(8),
    "9" => Some(9),
    "0" => Some(10),
    _ => None,
  }
}

fn paint_circle_stroke(window: &mut Window, cx: f32, cy: f32, r: f32, width: f32, color: Hsla) {
  let mut builder = PathBuilder::stroke(px(width));
  let steps = 48;
  for i in 0..=steps {
    let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
    let p = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
    if i == 0 {
      builder.move_to(p);
    } else {
      builder.line_to(p);
    }
  }
  if let Ok(path) = builder.build() {
    window.paint_path(path, color);
  }
}

#[cfg(test)]
mod tests {
  use super::{SwitchWinButton, key_bindings};
  use gpui_kit::{Action, KeyBinding, KeyContext, Keymap, Keystroke, actions};

  actions!(gui_tests, [DefaultTab]);

  #[test]
  fn win_tab_binding_overrides_root_navigation_only_in_modal() {
    let mut keymap = Keymap::new(vec![
      KeyBinding::new("tab", DefaultTab, Some("Root")),
      KeyBinding::new("shift-tab", DefaultTab, Some("Root")),
    ]);
    keymap.add_bindings(key_bindings());

    for key in ["tab", "shift-tab"] {
      let input = [Keystroke::parse(key).unwrap()];
      for (context, expected) in [
        ("GuessGameWin", &SwitchWinButton as &dyn Action),
        ("GuessGame", &DefaultTab as &dyn Action),
      ] {
        let contexts = [
          KeyContext::parse("Root").unwrap(),
          KeyContext::parse(context).unwrap(),
        ];
        let (bindings, pending) = keymap.bindings_for_input(&input, &contexts);
        assert!(!pending);
        assert!(bindings[0].action().partial_eq(expected));
      }
    }
  }
}

use crate::game::{
  GameState, GuessDirection, GuessResult, Level, MODES, PlayerStats, Proximity, default_stats_path,
};
use crate::gui_theme::{GuiPalette, accent_soft, border_strong, border_subtle, with_alpha};
use gpui::{
  AnimationExt, BorderStyle, Bounds, Context, Edges, FontWeight, Hsla, PathBuilder, Render,
  Window, canvas, div, fill, point, prelude::*, px, quad, rgb, rgba, size,
};
use gpui_kit::component::theme::{Theme, ThemeMode};

const MONO_FONT: &str = "DejaVu Sans Mono";
// Android reports its real safe-area insets shortly after the window opens.
// Until then, pad by a typical status bar height so nothing sits under it.
const ANDROID_STATUS_BAR_FALLBACK: f32 = 24.0;
const ANDROID_INSET_GRACE: std::time::Duration = std::time::Duration::from_secs(2);
// Keep the guess history row (track dots + chips) to one row so the page
// height stays put while playing.
const RECENT_GUESS_LIMIT: usize = 6;
const TRANSITION_DURATION: std::time::Duration = std::time::Duration::from_millis(600);
// Playing-screen layout metrics (kept in sync with render_playing/pill_button)
// so the morphing ring lands exactly on the real guess ring.
const GAME_RING_SIZE: f32 = 206.0;
const PLAY_TOP_PAD: f32 = 12.0;
const PILL_HEIGHT: f32 = 28.0;
const MODE_PILL_HEIGHT: f32 = 22.0;
const CONTENT_GAP: f32 = 12.0;

enum Screen {
  Difficulty,
  Playing {
    level: Level,
    level_key: String,
    state: GameState,
    message: String,
  },
  Stats,
  CustomSetup {
    min: u8,
    max: u8,
    max_attempts: Option<usize>,
  },
}

#[derive(Clone, Copy)]
enum ScreenFade {
  None,
  Out,
  In,
}

struct Transition {
  started: std::time::Instant,
  target: Screen,
}

pub struct MobileGuessGame {
  screen: Screen,
  transition: Option<Transition>,
  tick: u64,
  theme_override: bool,
  stats: PlayerStats,
  stats_path: Option<std::path::PathBuf>,
  #[cfg(target_os = "android")]
  created_at: std::time::Instant,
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

    let stats_path = default_stats_path();
    let stats = stats_path
      .as_deref()
      .map(PlayerStats::load)
      .unwrap_or_default();

    let this = Self {
      screen: Screen::Difficulty,
      transition: None,
      tick: 0,
      theme_override: false,
      stats,
      stats_path,
      #[cfg(target_os = "android")]
      created_at: std::time::Instant::now(),
    };
    #[cfg(target_os = "ios")]
    log::info!(
      target: "startup",
      "bounds={:?} viewport={:?} scale={}",
      window.bounds(),
      window.viewport_size(),
      window.scale_factor()
    );
    #[cfg(any(target_os = "ios", feature = "test-support"))]
    cx.observe_global::<crate::IosPreferences>(|this, cx| {
      let preferences = *cx.global::<crate::IosPreferences>();
      this.sync_ios_appearance(preferences.dark, cx);
    })
    .detach();
    #[cfg(not(target_os = "ios"))]
    cx.observe_window_appearance(window, |this, window, cx| {
      if !this.theme_override {
        Theme::sync_system_appearance(Some(window), cx);
        cx.notify();
      }
    })
    .detach();
    this
  }

  #[cfg(any(target_os = "ios", feature = "test-support"))]
  fn sync_ios_appearance(&self, dark: bool, cx: &mut Context<Self>) {
    if !self.theme_override {
      Theme::change(
        if dark {
          ThemeMode::Dark
        } else {
          ThemeMode::Light
        },
        None,
        cx,
      );
      cx.notify();
    }
  }

  fn start_game(&mut self, level: Level, cx: &mut Context<Self>) {
    let state = GameState::new(level);
    let message = match level {
      Level::Easy => "Pick one of the 10 numbers below.".to_string(),
      Level::Medium => "One of these 10 random numbers in 1–50 is the target.".to_string(),
      Level::Hard => "One of these 20 random numbers in 1–100 is the target.".to_string(),
      Level::Extreme => "One of these 20 random numbers in 1–250 is the target.".to_string(),
    };
    let level_key = MODES
      .iter()
      .find(|m| std::mem::discriminant(&m.level) == std::mem::discriminant(&level))
      .map(|m| m.name)
      .unwrap_or("Custom")
      .to_string();
    let target = Screen::Playing {
      level,
      level_key,
      state,
      message,
    };
    // Replaying from the win modal refreshes the play screen in place; only a
    // move from the difficulty menu needs the radar morph.
    if matches!(self.screen, Screen::Playing { .. }) {
      self.transition = None;
      self.screen = target;
      cx.notify();
    } else {
      self.begin_transition(target, cx);
    }
  }

  // Swap screens, morphing the sonar ring between them. A tap that arrives
  // mid-morph just completes it and is swallowed.
  fn begin_transition(&mut self, target: Screen, cx: &mut Context<Self>) {
    if cx.reduce_motion() {
      self.screen = target;
    } else if self.transition.is_some() {
      self.finish_transition(cx);
    } else {
      self.transition = Some(Transition {
        started: std::time::Instant::now(),
        target,
      });
    }
    cx.notify();
  }

  fn finish_transition(&mut self, cx: &mut Context<Self>) {
    if let Some(trans) = self.transition.take() {
      self.screen = trans.target;
      cx.notify();
    }
  }

  fn show_menu(&mut self, cx: &mut Context<Self>) {
    self.begin_transition(Screen::Difficulty, cx);
  }

  fn guess(&mut self, number: u8, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(cx);
      return;
    }
    if let Screen::Playing {
      level_key,
      state,
      message,
      ..
    } = &mut self.screen
    {
      if state.won() || state.lost() {
        return;
      }
      if state.max <= 10 && state.guesses.contains(&number) {
        return;
      }
      match state.guess(number) {
        GuessResult::OutOfRange => *message = "Enter a number in range!".into(),
        GuessResult::Won { attempts } => {
          *message = format!("Target locked! Frequency {number} confirmed.");
          self.stats.record_win(level_key, attempts);
          if let Some(path) = &self.stats_path {
            self.stats.save(path);
          }
        }
        GuessResult::Lost { .. } => {
          *message = format!("Out of tries — the number was {}.", state.secret);
          self.stats.record_loss(level_key);
          if let Some(path) = &self.stats_path {
            self.stats.save(path);
          }
        }
        GuessResult::TooLow | GuessResult::TooHigh => {
          let dir = if number < state.secret {
            "TOO LOW ▲"
          } else {
            "TOO HIGH ▼"
          };
          let suffix = match state.proximity() {
            Proximity::Hot => "Scorching close!",
            Proximity::Warm => "Warm echo detected.",
            _ => "Distant signal.",
          };
          *message = format!("{number} is {dir} — {suffix}");
        }
      }
    }
    cx.notify();
  }

  fn difficulty_button(
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::Stateful<gpui::Div> {
    pill_button("menu-btn", "Difficulty", palette)
      .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx)))
  }

  fn theme_toggle(palette: GuiPalette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
    let dark = Theme::global(cx).is_dark();
    pill_button(
      "theme-toggle",
      if dark {
        "☀ Arctic Sonar"
      } else {
        "☾ Deep Abyss"
      },
      palette,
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
    }))
  }

  fn render_transition(
    &self,
    trans: &Transition,
    w: f32,
    h: f32,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let to_game = matches!(trans.target, Screen::Playing { .. });

    // Radar geometry (mirrors the menu canvas) and the playing screen's ring
    // slot (mirrors render_playing paddings). Every radar element collapses
    // onto the ring slot, or expands out of it on the way back.
    let min_dim = w.min(h);
    let radar_r = min_dim * 0.46;
    let ring_r = GAME_RING_SIZE * 0.5;
    let center_x = w * 0.5;
    let radar_cy = h * 0.5;
    let slot_y = PLAY_TOP_PAD + PILL_HEIGHT + CONTENT_GAP + MODE_PILL_HEIGHT + CONTENT_GAP;
    let ring_cy = slot_y + ring_r;
    let (from_cy, to_cy) = if to_game {
      (radar_cy, ring_cy)
    } else {
      (ring_cy, radar_cy)
    };

    // 0x38 is the faint radar stroke; 0xE6 the lit guess-ring stroke.
    const RADAR_ALPHA: u8 = 0x38;
    const RING_ALPHA: u8 = 0xE6;

    let sweep_angle = (self.tick as f32 * 0.025) % std::f32::consts::TAU;
    let sweep_color: Hsla = rgba(with_alpha(palette.accent, 0x24)).into();

    let mut radar_layer = div().absolute().top_0().left_0().w_full().h_full();

    // Three concentric rings converge onto one. The outer one thickens and
    // brightens into the guess ring; the inner two merge and fade into it.
    for (index, scale) in [1.0_f32, 0.68, 0.35].into_iter().enumerate() {
      let outer = index == 0;
      let (from_r, to_r) = if to_game {
        (radar_r * scale, ring_r)
      } else {
        (ring_r, radar_r * scale)
      };
      let (from_alpha, to_alpha) = match (outer, to_game) {
        (true, true) => (RADAR_ALPHA, RING_ALPHA),
        (true, false) => (RING_ALPHA, RADAR_ALPHA),
        (false, true) => (RADAR_ALPHA, 0),
        (false, false) => (0, RADAR_ALPHA),
      };
      let (from_bw, to_bw) = match (outer, to_game) {
        (true, true) => (1.0, 3.0),
        (true, false) => (3.0, 1.0),
        _ => (1.0, 1.0),
      };
      let id = ["trans-ring-0", "trans-ring-1", "trans-ring-2"][index];

      radar_layer = radar_layer.child(
        div()
          .absolute()
          .left(px(center_x - from_r))
          .top(px(from_cy - from_r))
          .w(px(from_r * 2.0))
          .h(px(from_r * 2.0))
          .rounded_full()
          .border(px(from_bw))
          .border_color(rgba(with_alpha(palette.accent, from_alpha)))
          .with_animation(id, full_anim(), move |el, d| {
            let r = from_r + (to_r - from_r) * d;
            let alpha = from_alpha as f32 + (to_alpha as f32 - from_alpha as f32) * d;
            let bw = from_bw + (to_bw - from_bw) * d;
            el.left(px(center_x - r))
              .top(px(from_cy + (to_cy - from_cy) * d - r))
              .w(px(r * 2.0))
              .h(px(r * 2.0))
              .border(px(bw))
              .border_color(rgba(with_alpha(palette.accent, alpha as u8)))
          }),
      );
    }

    // The crosshair contracts into the center (and grows back on the reverse).
    let (len_from, len_to) = if to_game { (1.0, 0.0) } else { (0.0, 1.0) };
    let (cross_from, cross_to) = if to_game {
      (RADAR_ALPHA, 0)
    } else {
      (0, RADAR_ALPHA)
    };
    let cross_color = rgba(with_alpha(palette.accent, cross_from));

    let h_line = div()
      .absolute()
      .left(px(center_x - w * len_from * 0.5))
      .top(px(from_cy - 0.5))
      .w(px(w * len_from))
      .h(px(1.0))
      .bg(cross_color)
      .with_animation("trans-cross-h", full_anim(), move |el, d| {
        let len = len_from + (len_to - len_from) * d;
        let alpha = cross_from as f32 + (cross_to as f32 - cross_from as f32) * d;
        el.left(px(center_x - w * len * 0.5))
          .top(px(from_cy + (to_cy - from_cy) * d - 0.5))
          .w(px(w * len))
          .bg(rgba(with_alpha(palette.accent, alpha as u8)))
      });

    let v_line = div()
      .absolute()
      .left(px(center_x - 0.5))
      .top(px(from_cy - h * len_from * 0.5))
      .w(px(1.0))
      .h(px(h * len_from))
      .bg(cross_color)
      .with_animation("trans-cross-v", full_anim(), move |el, d| {
        let len = len_from + (len_to - len_from) * d;
        let alpha = cross_from as f32 + (cross_to as f32 - cross_from as f32) * d;
        el.left(px(center_x - 0.5))
          .top(px(from_cy + (to_cy - from_cy) * d - h * len * 0.5))
          .h(px(h * len))
          .bg(rgba(with_alpha(palette.accent, alpha as u8)))
      });

    // The rotating sweep shrinks with the radar, then hands over to the ring.
    let (side_from, side_to) = if to_game {
      (radar_r * 2.0, GAME_RING_SIZE)
    } else {
      (GAME_RING_SIZE, radar_r * 2.0)
    };
    let sweep = canvas(
      |_, _, _| {},
      move |bounds, _, window, _| {
        let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
        let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
        let r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5;
        if r <= 0.0 {
          return;
        }
        let mut path = PathBuilder::fill();
        path.move_to(point(px(cx), px(cy)));
        let steps = 18;
        for i in 0..=steps {
          let a = sweep_angle + (i as f32 / steps as f32) * 0.65;
          path.line_to(point(px(cx + r * a.cos()), px(cy + r * a.sin())));
        }
        path.close();
        if let Ok(path) = path.build() {
          window.paint_path(path, sweep_color);
        }
      },
    )
    .absolute()
    .left(px(center_x - side_from * 0.5))
    .top(px(from_cy - side_from * 0.5))
    .w(px(side_from))
    .h(px(side_from))
    .with_animation("trans-sweep", full_anim(), move |el, d| {
      let side = side_from + (side_to - side_from) * d;
      let cy = from_cy + (to_cy - from_cy) * d;
      let opacity = if to_game {
        (1.0 - (d - 0.6) / 0.4).clamp(0.0, 1.0)
      } else {
        (d / 0.4).clamp(0.0, 1.0)
      };
      el.left(px(center_x - side * 0.5))
        .top(px(cy - side * 0.5))
        .w(px(side))
        .h(px(side))
        .opacity(opacity)
    });

    radar_layer = radar_layer.child(h_line).child(v_line).child(sweep);

    let source: gpui::AnyElement = match &self.screen {
      Screen::Difficulty => self.render_menu(palette, cx, ScreenFade::Out),
      Screen::Playing {
        level,
        state,
        message,
        ..
      } => self.render_playing(palette, *level, state, message, cx, ScreenFade::Out),
      _ => div().into_any_element(),
    };
    let destination: gpui::AnyElement = match &trans.target {
      Screen::Difficulty => self.render_menu(palette, cx, ScreenFade::In),
      Screen::Playing {
        level,
        state,
        message,
        ..
      } => self.render_playing(palette, *level, state, message, cx, ScreenFade::In),
      _ => div().into_any_element(),
    };

    div()
      .relative()
      .flex_1()
      .w_full()
      .overflow_hidden()
      .flex()
      .flex_col()
      .child(radar_layer)
      .child(source)
      .child(
        div()
          .absolute()
          .top_0()
          .right_0()
          .bottom_0()
          .left_0()
          .flex()
          .flex_col()
          .child(destination),
      )
      .into_any_element()
  }

  fn render_menu(
    &self,
    palette: GuiPalette,
    cx: &mut Context<Self>,
    fade: ScreenFade,
  ) -> gpui::AnyElement {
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

    // While morphing, the transition overlay owns the radar, so the steady
    // canvas is skipped to avoid drawing it twice.
    let radar = matches!(fade, ScreenFade::None).then(|| radar_bg.into_any_element());

    let mut cards = div().w_full().flex().flex_col().gap(px(11.0));
    for (index, mode) in MODES.iter().enumerate() {
      let badge = mode.level.difficulty_meta();
      let level = mode.level;
      let extreme = matches!(level, Level::Extreme);

      cards = cards.child(
        div()
          .id(("mode", index))
          .w_full()
          .px(px(16.0))
          .py(px(13.0))
          .rounded(px(16.0))
          .border_1()
          .border_color(if extreme {
            rgb(palette.hot)
          } else {
            rgba(border_strong(palette.accent))
          })
          .bg(if extreme {
            rgba(with_alpha(palette.hot, 0x1C))
          } else {
            rgb(palette.surface_elevated)
          })
          .cursor_pointer()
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
                  .px(px(9.0))
                  .py(px(2.0))
                  .rounded_full()
                  .bg(rgba(accent_soft(palette.accent)))
                  .font_family(MONO_FONT)
                  .font_weight(FontWeight::BOLD)
                  .text_xs()
                  .text_color(rgb(if extreme {
                    palette.hot
                  } else {
                    palette.accent
                  }))
                  .child(badge),
              ),
          )
          .on_click(cx.listener(move |this, _, _, cx| this.start_game(level, cx))),
      );
    }

    let toggle = div()
      .absolute()
      .top(px(10.0))
      .right(px(10.0))
      .child(Self::theme_toggle(palette, cx));
    let toggle = match fade {
      ScreenFade::None => toggle.into_any_element(),
      ScreenFade::Out => toggle
        .with_animation("menu-toggle-out", content_out_anim(), |el, d| el.opacity(1.0 - d))
        .into_any_element(),
      ScreenFade::In => toggle
        .with_animation("menu-toggle-in", content_in_anim(), |el, d| el.opacity(d))
        .into_any_element(),
    };

    let content = div()
      .relative()
      .w_full()
      .max_w(px(400.0))
      .flex()
      .flex_col()
      .items_center()
      .child(
        div()
          .font_family(MONO_FONT)
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_size(px(38.0))
          .line_height(px(38.0))
          .text_color(rgb(palette.foreground))
          .child("THERMAL"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_size(px(38.0))
          .line_height(px(38.0))
          .text_color(rgb(palette.accent))
          .mb(px(8.0))
          .child("SONAR"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .text_color(rgb(palette.muted))
          .mb(px(20.0))
          .child("ACOUSTIC CANDIDATE LOCATOR"),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.accent))
          .mb(px(12.0))
          .child("— SELECT SECTOR DENSITY —"),
      )
      .child(cards)
      .child(
        div()
          .flex()
          .gap(px(10.0))
          .mt(px(12.0))
          .child(
            div()
              .id("mobile-custom")
              .px(px(14.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .border_1()
              .border_color(rgba(border_subtle(palette.muted)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child("CUSTOM")
              .on_click(cx.listener(|this, _, _, cx| {
                this.screen = Screen::CustomSetup {
                  min: 1,
                  max: 100,
                  max_attempts: Some(10),
                };
                cx.notify();
              })),
          )
          .child(
            div()
              .id("mobile-stats")
              .px(px(14.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .border_1()
              .border_color(rgba(border_subtle(palette.muted)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.foreground))
              .child(format!("STATS ({})", self.stats.current_streak))
              .on_click(cx.listener(|this, _, _, cx| {
                this.screen = Screen::Stats;
                cx.notify();
              })),
          ),
      );
    let content = match fade {
      ScreenFade::None => content.into_any_element(),
      ScreenFade::Out => content
        .with_animation("menu-content-out", content_out_anim(), |el, d| el.opacity(1.0 - d))
        .into_any_element(),
      ScreenFade::In => content
        .with_animation("menu-content-in", content_in_anim(), |el, d| el.opacity(d))
        .into_any_element(),
    };

    div()
      .relative()
      .flex_1()
      .w_full()
      .overflow_hidden()
      .flex()
      .items_center()
      .justify_center()
      .px(px(16.0))
      .py(px(20.0))
      .children(radar)
      .child(toggle)
      .child(content)
      .into_any_element()
  }

  fn render_playing(
    &self,
    palette: GuiPalette,
    level: Level,
    state: &GameState,
    message: &str,
    cx: &mut Context<Self>,
    fade: ScreenFade,
  ) -> gpui::AnyElement {
    let proximity = state.proximity();
    let prox_color = palette.proximity_color(proximity);
    let last_dir = state.last_direction();
    let is_low_active = last_dir == Some(GuessDirection::Low);
    let is_high_active = last_dir == Some(GuessDirection::High);

    let hint_pill = if let Some(hint) = &state.hint_text {
      div()
        .px(px(10.0))
        .py(px(3.0))
        .h(px(MODE_PILL_HEIGHT))
        .rounded_full()
        .bg(rgba(accent_soft(palette.accent)))
        .border_1()
        .border_color(rgb(palette.accent))
        .font_family(MONO_FONT)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.accent))
        .child(hint.clone())
        .into_any_element()
    } else {
      div()
        .id("mobile-hint")
        .px(px(10.0))
        .py(px(3.0))
        .h(px(MODE_PILL_HEIGHT))
        .rounded_full()
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgba(border_subtle(palette.muted)))
        .font_family(MONO_FONT)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.muted))
        .child("HINT")
        .on_click(cx.listener(|this, _, _, cx| {
          this.trigger_hint(cx);
        }))
        .into_any_element()
    };

    let mode_pill = div()
      .w_full()
      .flex()
      .justify_center()
      .items_center()
      .gap(px(8.0))
      .child(
        div()
          .px(px(12.0))
          .py(px(3.0))
          .h(px(MODE_PILL_HEIGHT))
          .rounded_full()
          .bg(rgba(accent_soft(palette.accent)))
          .border_1()
          .border_color(rgba(border_subtle(palette.accent)))
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.accent))
          .child(level.pill_label()),
      )
      .child(hint_pill);

    let dir_low = div()
      .w(px(58.0))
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
          .text_size(px(10.0))
          .font_weight(FontWeight::BOLD)
          .whitespace_nowrap()
          .child("TOO LOW"),
      );

    let dir_high = div()
      .w(px(58.0))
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
          .text_size(px(10.0))
          .font_weight(FontWeight::BOLD)
          .whitespace_nowrap()
          .child("TOO HIGH"),
      );

    let pulse_ring = div()
      .w(px(GAME_RING_SIZE))
      .h(px(GAME_RING_SIZE))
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
          .text_size(px(26.0))
          .line_height(px(38.0))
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
      .gap(px(10.0))
      .child(dir_low)
      .child(pulse_ring)
      .child(dir_high);

    let feedback_line = div().w_full().flex().justify_center().child(
      div()
        .text_center()
        .font_family(MONO_FONT)
        .text_xs()
        .text_color(rgb(palette.muted))
        .child(message.to_string()),
    );

    let controls = div()
      .w_full()
      .flex()
      .items_center()
      .justify_between()
      .child(Self::difficulty_button(palette, cx))
      .child(Self::theme_toggle(palette, cx));

    let numberline_card = self.render_numberline(palette, state);
    let candidates_panel = self.render_candidates_panel(palette, state, cx);

    let mut page = div().relative().flex_1().w_full().child(
      div()
        .id("playing-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .items_center()
        .px(px(14.0))
        .py(px(PLAY_TOP_PAD))
        .pb(px(16.0 + bottom_inset()))
        .child(
          div()
            .w_full()
            .max_w(px(420.0))
            .flex()
            .flex_col()
            .gap(px(CONTENT_GAP))
            .child(controls)
            .child(mode_pill)
            .child(proximity_zone)
            .child(feedback_line)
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

    match fade {
      ScreenFade::None => page.into_any_element(),
      ScreenFade::Out => page
        .with_animation("play-out", content_out_anim(), |el, d| el.opacity(1.0 - d))
        .into_any_element(),
      ScreenFade::In => page
        .with_animation("play-in", content_in_anim(), |el, d| el.opacity(d))
        .into_any_element(),
    }
  }

  fn trigger_hint(&mut self, cx: &mut Context<Self>) {
    if let Screen::Playing { state, .. } = &mut self.screen
      && !state.won()
      && !state.lost()
    {
      state.use_hint();
      cx.notify();
    }
  }

  fn start_custom_game(&mut self, min: u8, max: u8, max_attempts: Option<usize>, cx: &mut Context<Self>) {
    let state = GameState::new_custom(min, max, max_attempts);
    self.transition = None;
    self.screen = Screen::Playing {
      level: Level::Hard,
      level_key: "Custom".to_string(),
      state,
      message: format!("Custom range {min}–{max}. Good luck!"),
    };
    cx.notify();
  }

  fn render_stats(&self, palette: GuiPalette, cx: &mut Context<Self>) -> gpui::AnyElement {
    let mut rows = Vec::new();
    for name in ["Easy", "Medium", "Hard", "Extreme", "Custom"] {
      let s = self.stats.by_level.get(name).cloned().unwrap_or_default();
      let best = s
        .best_attempts
        .map(|b| b.to_string())
        .unwrap_or_else(|| "—".to_string());
      rows.push(
        div()
          .flex()
          .justify_between()
          .items_center()
          .px(px(12.0))
          .py(px(8.0))
          .rounded(px(8.0))
          .bg(rgb(palette.surface))
          .border_1()
          .border_color(rgba(border_subtle(palette.muted)))
          .font_family(MONO_FONT)
          .text_xs()
          .child(
            div()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child(name),
          )
          .child(
            div()
              .text_color(rgb(palette.foreground))
              .child(format!(
                "{}W/{}P ({}%) · Best: {}",
                s.games_won,
                s.games_played,
                s.win_rate_pct(),
                best
              )),
          ),
      );
    }

    div()
      .flex_1()
      .w_full()
      .flex()
      .items_center()
      .justify_center()
      .px(px(16.0))
      .child(
        div()
          .w_full()
          .max_w(px(360.0))
          .flex()
          .flex_col()
          .gap(px(10.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_base()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child("PLAYER STATS"),
          )
          .child(
            div()
              .font_family(MONO_FONT)
              .text_xs()
              .text_color(rgb(palette.foreground))
              .child(format!(
                "Streak: {} · Best: {}",
                self.stats.current_streak, self.stats.best_streak
              )),
          )
          .children(rows)
          .child(
            div()
              .flex()
              .gap(px(10.0))
              .mt(px(6.0))
              .child(
                div()
                  .id("mobile-stats-back")
                  .px(px(14.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.accent))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.background))
                  .child("BACK")
                  .on_click(cx.listener(|this, _, _, cx| {
                    this.screen = Screen::Difficulty;
                    cx.notify();
                  })),
              )
              .child(
                div()
                  .id("mobile-stats-reset")
                  .px(px(14.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.surface))
                  .border_1()
                  .border_color(rgba(border_subtle(palette.muted)))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .text_color(rgb(palette.muted))
                  .child("RESET")
                  .on_click(cx.listener(|this, _, _, cx| {
                    this.stats = PlayerStats::default();
                    if let Some(path) = &this.stats_path {
                      this.stats.save(path);
                    }
                    cx.notify();
                  })),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_custom_setup(
    &self,
    palette: GuiPalette,
    min: u8,
    max: u8,
    max_attempts: Option<usize>,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let tries_label = max_attempts
      .map(|a| a.to_string())
      .unwrap_or_else(|| "UNLIMITED".to_string());

    div()
      .flex_1()
      .w_full()
      .flex()
      .items_center()
      .justify_center()
      .px(px(16.0))
      .child(
        div()
          .w_full()
          .max_w(px(340.0))
          .flex()
          .flex_col()
          .gap(px(10.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_base()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child("CUSTOM MODE"),
          )
          .child(
            div()
              .flex()
              .justify_between()
              .items_center()
              .px(px(12.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .font_family(MONO_FONT)
              .text_xs()
              .child(format!("MIN: {min}"))
              .child(
                div()
                  .flex()
                  .gap(px(8.0))
                  .child(
                    div()
                      .id("m-min-dec")
                      .px(px(10.0))
                      .py(px(4.0))
                      .bg(rgb(palette.background))
                      .rounded(px(6.0))
                      .child("-")
                      .on_click(cx.listener(|this, _, _, cx| {
                        if let Screen::CustomSetup { min, .. } = &mut this.screen {
                          *min = min.saturating_sub(5).max(1);
                          cx.notify();
                        }
                      })),
                  )
                  .child(
                    div()
                      .id("m-min-inc")
                      .px(px(10.0))
                      .py(px(4.0))
                      .bg(rgb(palette.background))
                      .rounded(px(6.0))
                      .child("+")
                      .on_click(cx.listener(|this, _, _, cx| {
                        if let Screen::CustomSetup { min, max, .. } = &mut this.screen {
                          *min = (*min + 5).min(max.saturating_sub(1));
                          cx.notify();
                        }
                      })),
                  ),
              ),
          )
          .child(
            div()
              .flex()
              .justify_between()
              .items_center()
              .px(px(12.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .font_family(MONO_FONT)
              .text_xs()
              .child(format!("MAX: {max}"))
              .child(
                div()
                  .flex()
                  .gap(px(8.0))
                  .child(
                    div()
                      .id("m-max-dec")
                      .px(px(10.0))
                      .py(px(4.0))
                      .bg(rgb(palette.background))
                      .rounded(px(6.0))
                      .child("-")
                      .on_click(cx.listener(|this, _, _, cx| {
                        if let Screen::CustomSetup { min, max, .. } = &mut this.screen {
                          *max = max.saturating_sub(10).max(min.saturating_add(1));
                          cx.notify();
                        }
                      })),
                  )
                  .child(
                    div()
                      .id("m-max-inc")
                      .px(px(10.0))
                      .py(px(4.0))
                      .bg(rgb(palette.background))
                      .rounded(px(6.0))
                      .child("+")
                      .on_click(cx.listener(|this, _, _, cx| {
                        if let Screen::CustomSetup { max, .. } = &mut this.screen {
                          *max = (*max + 10).min(250);
                          cx.notify();
                        }
                      })),
                  ),
              ),
          )
          .child(
            div()
              .flex()
              .justify_between()
              .items_center()
              .px(px(12.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .font_family(MONO_FONT)
              .text_xs()
              .child(format!("TRIES: {tries_label}"))
              .child(
                div()
                  .flex()
                  .gap(px(8.0))
                  .child(
                    div()
                      .id("m-tries-dec")
                      .px(px(10.0))
                      .py(px(4.0))
                      .bg(rgb(palette.background))
                      .rounded(px(6.0))
                      .child("-")
                      .on_click(cx.listener(|this, _, _, cx| {
                        if let Screen::CustomSetup { max_attempts, .. } = &mut this.screen {
                          *max_attempts = match *max_attempts {
                            Some(n) if n > 1 => Some(n - 1),
                            Some(_) => None,
                            None => Some(20),
                          };
                          cx.notify();
                        }
                      })),
                  )
                  .child(
                    div()
                      .id("m-tries-inc")
                      .px(px(10.0))
                      .py(px(4.0))
                      .bg(rgb(palette.background))
                      .rounded(px(6.0))
                      .child("+")
                      .on_click(cx.listener(|this, _, _, cx| {
                        if let Screen::CustomSetup { max_attempts, .. } = &mut this.screen {
                          *max_attempts = match *max_attempts {
                            Some(n) => Some((n + 1).min(50)),
                            None => Some(1),
                          };
                          cx.notify();
                        }
                      })),
                  ),
              ),
          )
          .child(
            div()
              .flex()
              .gap(px(10.0))
              .mt(px(6.0))
              .child(
                div()
                  .id("m-custom-start")
                  .px(px(14.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.accent))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.background))
                  .child("START")
                  .on_click(cx.listener(move |this, _, _, cx| {
                    this.start_custom_game(min, max, max_attempts, cx);
                  })),
              )
              .child(
                div()
                  .id("m-custom-back")
                  .px(px(14.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.surface))
                  .border_1()
                  .border_color(rgba(border_subtle(palette.muted)))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .text_color(rgb(palette.muted))
                  .child("BACK")
                  .on_click(cx.listener(|this, _, _, cx| {
                    this.screen = Screen::Difficulty;
                    cx.notify();
                  })),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_numberline(&self, palette: GuiPalette, state: &GameState) -> gpui::AnyElement {
    let min_b = state.min_bound;
    let max_b = state.max_bound;
    let max_val = state.max;
    let denom = f32::from(max_val.saturating_sub(1).max(1));
    let left_frac = f32::from(min_b.saturating_sub(1)) / denom;
    let right_frac = f32::from(max_b.saturating_sub(1)) / denom;

    // When older guesses are dropped, the "…" marker takes one slot so the
    // history still fits on a single row and the page height stays put.
    let truncated = state.guesses.len() > RECENT_GUESS_LIMIT;
    let shown = if truncated {
      RECENT_GUESS_LIMIT - 1
    } else {
      RECENT_GUESS_LIMIT
    };

    let dots: Vec<(f32, u32, bool)> = state
      .guesses
      .iter()
      .take(shown)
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
      if truncated {
        chips = chips.child(
          div()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child("…"),
        );
      }
      for &g in state.guesses.iter().take(shown).rev() {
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
      .px(px(14.0))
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
  ) -> gpui::AnyElement {
    let buttons = state.current_buttons();
    let label = if state.max <= 10 {
      "OPTIONS (1 – 10)".to_string()
    } else {
      format!("{} RANDOM OPTIONS IN 1 – {}", buttons.len(), state.max)
    };

    let won = state.won();
    let over = won || state.lost();
    let mut grid = div().w_full().grid().grid_cols(5).gap(px(8.0));
    for &number in buttons {
      let is_winner = won && number == state.secret;
      let disabled = over || (state.max <= 10 && state.guesses.contains(&number));
      let btn = div()
        .id(("guess", usize::from(number)))
        .h(px(46.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_winner {
          rgb(palette.win).into()
        } else {
          rgba(border_strong(palette.accent))
        })
        .bg(if is_winner {
          rgba(with_alpha(palette.win, 0x2E))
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
        } else {
          palette.foreground
        }))
        .child(number.to_string());

      let btn = if is_winner {
        btn
      } else if disabled {
        btn.opacity(0.22).line_through()
      } else {
        btn
          .cursor_pointer()
          .active(|s| s.bg(rgba(accent_soft(palette.accent))))
          .on_click(cx.listener(move |this, _, _, cx| this.guess(number, cx)))
      };
      grid = grid.child(btn);
    }

    div()
      .w_full()
      .rounded(px(18.0))
      .bg(rgb(palette.surface_elevated))
      .border_1()
      .border_color(rgba(border_subtle(palette.accent)))
      .p(px(12.0))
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
  ) -> gpui::AnyElement {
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

        let halo_bounds = Bounds {
          origin: point(px(cx - r), px(cy - r)),
          size: size(px(r * 2.0), px(r * 2.0)),
        };
        window.paint_quad(fill(halo_bounds, rgba(with_alpha(win_hex, 0x16))).corner_radii(px(r)));

        paint_circle_stroke(
          window,
          cx,
          cy,
          r,
          1.0,
          rgba(with_alpha(win_hex, 0x45)).into(),
        );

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
      .absolute()
      .top_0()
      .right_0()
      .bottom_0()
      .left_0()
      .occlude()
      .bg(rgba(with_alpha(palette.background, 0xCC)))
      .flex()
      .items_center()
      .justify_center()
      .px(px(18.0))
      .child(
        div()
          .relative()
          .w_full()
          .max_w(px(340.0))
          .rounded(px(20.0))
          .bg(rgb(palette.surface))
          .border_1()
          .border_color(rgba(with_alpha(palette.win, 0x88)))
          .p(px(22.0))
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
              .w(px(92.0))
              .h(px(92.0))
              .flex()
              .items_center()
              .justify_center()
              .child(lock_reticle)
              .child(
                div()
                  .relative()
                  .font_family(MONO_FONT)
                  .text_size(px(38.0))
                  .line_height(px(40.0))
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
                  .id("replay")
                  .h(px(44.0))
                  .px(px(10.0))
                  .rounded(px(12.0))
                  .bg(rgb(palette.win))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(0x031F14))
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("New Scan")
                  .on_click(cx.listener(move |this, _, _, cx| this.start_game(level, cx))),
              )
              .child(
                div()
                  .id("win-menu")
                  .h(px(44.0))
                  .px(px(10.0))
                  .rounded(px(12.0))
                  .border_1()
                  .border_color(rgba(border_strong(palette.accent)))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(palette.foreground))
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("Change Difficulty")
                  .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx))),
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
  ) -> gpui::AnyElement {
    let loss_hex = palette.hot;

    div()
      .id("loss-modal-overlay")
      .absolute()
      .top_0()
      .right_0()
      .bottom_0()
      .left_0()
      .occlude()
      .bg(rgba(with_alpha(palette.background, 0xCC)))
      .flex()
      .items_center()
      .justify_center()
      .px(px(18.0))
      .child(
        div()
          .relative()
          .w_full()
          .max_w(px(340.0))
          .rounded(px(20.0))
          .bg(rgb(palette.surface))
          .border_1()
          .border_color(rgba(with_alpha(loss_hex, 0x88)))
          .p(px(22.0))
          .flex()
          .flex_col()
          .items_center()
          .gap(px(12.0))
          .child(
            div()
              .px(px(12.0))
              .py(px(4.0))
              .rounded_full()
              .bg(rgba(with_alpha(loss_hex, 0x1E)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::EXTRA_BOLD)
              .text_color(rgb(loss_hex))
              .child("SIGNAL LOST"),
          )
          .child(
            div()
              .w(px(92.0))
              .h(px(92.0))
              .rounded_full()
              .border_2()
              .border_color(rgba(with_alpha(loss_hex, 0x55)))
              .flex()
              .items_center()
              .justify_center()
              .child(
                div()
                  .font_family(MONO_FONT)
                  .text_size(px(38.0))
                  .line_height(px(40.0))
                  .font_weight(FontWeight::EXTRA_BOLD)
                  .text_color(rgb(palette.foreground))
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
                  .id("loss-replay")
                  .h(px(44.0))
                  .px(px(10.0))
                  .rounded(px(12.0))
                  .bg(rgb(loss_hex))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(palette.background))
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("New Scan")
                  .on_click(cx.listener(move |this, _, _, cx| this.start_game(level, cx))),
              )
              .child(
                div()
                  .id("loss-menu")
                  .h(px(44.0))
                  .px(px(10.0))
                  .rounded(px(12.0))
                  .border_1()
                  .border_color(rgba(border_strong(palette.accent)))
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_color(rgb(palette.foreground))
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .whitespace_nowrap()
                  .cursor_pointer()
                  .child("Change Difficulty")
                  .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx))),
              ),
          ),
      )
      .into_any_element()
  }
}

// Top safe-area inset (status bar / notch) in logical pixels.
fn status_bar_inset() -> f32 {
  #[cfg(target_os = "android")]
  {
    // gpui-mobile derives these from the window's content rect, which only
    // excludes the system bars once the activity is edge-to-edge (see
    // MainActivity). Zero also means "not reported yet", so fall back.
    let reported = gpui_mobile::android::jni::platform()
      .and_then(|platform| platform.primary_window())
      .map(|window| window.safe_area_insets_logical().top)
      .unwrap_or(0.0);
    if reported > 0.0 {
      reported
    } else {
      ANDROID_STATUS_BAR_FALLBACK
    }
  }
  #[cfg(target_os = "ios")]
  {
    gpui_mobile::safe_area_insets().0
  }
  #[cfg(not(any(target_os = "android", target_os = "ios")))]
  {
    0.0
  }
}

fn bottom_inset() -> f32 {
  #[cfg(target_os = "android")]
  {
    gpui_mobile::android::jni::platform()
      .and_then(|platform| platform.primary_window())
      .map(|window| window.safe_area_insets_logical().bottom)
      .unwrap_or(0.0)
  }
  #[cfg(target_os = "ios")]
  {
    gpui_mobile::safe_area_insets().1
  }
  #[cfg(not(any(target_os = "android", target_os = "ios")))]
  {
    0.0
  }
}

impl MobileGuessGame {
  // Whether Android hasn't reported its status bar inset yet.
  fn waiting_for_insets(&self) -> bool {
    #[cfg(target_os = "android")]
    {
      self.created_at.elapsed() < ANDROID_INSET_GRACE
        && gpui_mobile::android::jni::platform()
          .and_then(|platform| platform.primary_window())
          .map(|window| window.safe_area_insets_logical().top <= 0.0)
          .unwrap_or(true)
    }
    #[cfg(not(target_os = "android"))]
    {
      false
    }
  }
}

impl Render for MobileGuessGame {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let radar_visible = matches!(self.screen, Screen::Difficulty)
      || self
        .transition
        .as_ref()
        .is_some_and(|t| matches!(t.target, Screen::Difficulty));
    let animate = radar_visible
      || matches!(&self.screen, Screen::Playing { state, .. } if state.won() || state.lost());
    let waiting_for_insets = self.waiting_for_insets();
    if (animate || waiting_for_insets) && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        if !this.waiting_for_insets() {
          this.tick = this.tick.wrapping_add(1);
        }
        cx.notify();
      });
    }

    let dark = Theme::global(cx).is_dark();
    let palette = GuiPalette::new(dark);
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

    let top_pad = status_bar_inset() + 8.0;
    let viewport = window.viewport_size();
    let body = match &self.transition {
      Some(trans) => self.render_transition(
        trans,
        f32::from(viewport.width),
        f32::from(viewport.height) - top_pad,
        palette,
        cx,
      ),
      None => match &self.screen {
        Screen::Difficulty => self.render_menu(palette, cx, ScreenFade::None),
        Screen::Playing {
          level,
          state,
          message,
          ..
        } => self.render_playing(palette, *level, state, message, cx, ScreenFade::None),
        Screen::Stats => self.render_stats(palette, cx),
        Screen::CustomSetup {
          min,
          max,
          max_attempts,
        } => self.render_custom_setup(palette, *min, *max, *max_attempts, cx),
      },
    };

    if self.transition.is_some() && !cx.reduce_motion() {
      // Watchdog only: the visuals run on GPUI's own animations.
      cx.on_next_frame(window, |this, _, cx| {
        let done = this
          .transition
          .as_ref()
          .is_none_or(|t| t.started.elapsed() >= TRANSITION_DURATION);
        if done {
          this.finish_transition(cx);
        }
        cx.notify();
      });
    }

    let app = div()
      .relative()
      .size_full()
      .flex()
      .flex_col()
      .bg(rgb(palette.background))
      .text_color(rgb(palette.foreground))
      .child(
        div()
          .flex_1()
          .w_full()
          .flex()
          .flex_col()
          .pt(px(top_pad))
          .child(body),
      );
    app
  }
}


fn pill_button(
  id: &'static str,
  label: &'static str,
  palette: GuiPalette,
) -> gpui::Stateful<gpui::Div> {
  div()
    .id(id)
    .px(px(12.0))
    .h(px(PILL_HEIGHT))
    .flex()
    .items_center()
    .justify_center()
    .rounded_full()
    .border_1()
    .border_color(rgba(border_strong(palette.accent)))
    .text_color(rgb(palette.foreground))
    .text_xs()
    .font_weight(FontWeight::SEMIBOLD)
    .whitespace_nowrap()
    .cursor_pointer()
    .child(label)
}

fn full_anim() -> gpui::Animation {
  gpui::Animation::new(TRANSITION_DURATION).with_easing(ease_in_out)
}

// Content leaves during the first 60% of the morph, enters during the last 40%.
fn content_out_anim() -> gpui::Animation {
  gpui::Animation::new(TRANSITION_DURATION)
    .with_easing(|d| ease_in_out((d / 0.6).min(1.0)))
}

fn content_in_anim() -> gpui::Animation {
  gpui::Animation::new(TRANSITION_DURATION)
    .with_easing(|d| ease_in_out(((d - 0.6) / 0.4).max(0.0)))
}

fn ease_in_out(d: f32) -> f32 {
  if d < 0.5 {
    2.0 * d * d
  } else {
    let x = -2.0 * d + 2.0;
    1.0 - x * x * 0.5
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
      let card_color: gpui::Hsla =
        gpui::rgb(crate::gui_theme::GuiPalette::new(false).surface_elevated).into();
      let mode_quads: Vec<_> = quads
        .iter()
        .filter(|quad| quad.background.as_solid() == Some(card_color))
        .collect();
      assert!(
        mode_quads
          .iter()
          .any(|quad| quad.bounds.size.width.0 > 0.0 && quad.bounds.size.height.0 > 0.0),
        "difficulty mode cards were not laid out: {mode_quads:?}"
      );
    });
  }

  #[cfg(feature = "test-support")]
  #[gpui::test]
  fn ios_preferences_follow_system_until_manual_override(cx: &mut gpui::TestAppContext) {
    use gpui_kit::component::theme::{Theme, ThemeMode};

    cx.update(|cx| {
      gpui_kit::init(cx);
      Theme::change(ThemeMode::Light, None, cx);
    });
    let (game, cx) = cx.add_window_view(super::MobileGuessGame::new);
    cx.update(|_, cx| {
      crate::IosPreferences {
        dark: true,
        reduce_motion: true,
      }
      .apply(cx);
    });
    cx.update(|_, cx| {
      assert!(Theme::global(cx).is_dark());
      assert!(cx.reduce_motion());
    });
    cx.update(|_, cx| {
      game.update(cx, |game, _| game.theme_override = true);
    });
    cx.update(|_, cx| {
      crate::IosPreferences {
        dark: false,
        reduce_motion: false,
      }
      .apply(cx);
    });
    cx.update(|_, cx| {
      assert!(
        Theme::global(cx).is_dark(),
        "system change replaced manual theme"
      );
      assert!(
        !cx.reduce_motion(),
        "theme override must not override accessibility"
      );
    });
  }

}

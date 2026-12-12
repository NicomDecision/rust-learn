use crate::game::{
  GameState, GuessDirection, GuessResult, Level, MODES, PlayerStats, Proximity, default_stats_path,
};
use crate::gui_theme::{
  GuiPalette, StatEmoji, accent_soft, border_strong, border_subtle, stat_emoji, with_alpha,
};
use crate::i18n::{self, Lang};
use crate::settings::{Settings, ThemePref, default_settings_path};
use gpui::{
  AnimationExt, BorderStyle, Bounds, Context, Edges, FontWeight, Hsla, PathBuilder, Pixels, Render,
  Window, canvas, div, fill, point, prelude::*, px, quad, rgb, rgba, size,
};
use gpui_kit::component::theme::{Theme, ThemeMode};
use rust_i18n::t;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

const MONO_FONT: &str = "DejaVu Sans Mono";
// Android reports its real safe-area insets shortly after the window opens.
// Until then, pad by a typical status bar height so nothing sits under it.
const ANDROID_STATUS_BAR_FALLBACK: f32 = 24.0;
const ANDROID_INSET_GRACE: std::time::Duration = std::time::Duration::from_secs(2);
// Keep the guess history row (track dots + chips) to one row so the page
// height stays put while playing.
const RECENT_GUESS_LIMIT: usize = 6;
const TRANSITION_DURATION: std::time::Duration = std::time::Duration::from_millis(600);
const FLIGHT_DURATION: std::time::Duration = std::time::Duration::from_millis(280);
const FANFARE_DURATION: std::time::Duration = std::time::Duration::from_millis(1200);
// Playing-screen layout metrics (kept in sync with render_playing/pill_button)
// so the morphing ring lands exactly on the real guess ring.
const GAME_RING_SIZE: f32 = 206.0;
const PLAY_TOP_PAD: f32 = 12.0;
const PILL_HEIGHT: f32 = 28.0;
const MODE_PILL_HEIGHT: f32 = 22.0;
const CONTENT_GAP: f32 = 12.0;

#[derive(Clone)]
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
  Settings,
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

struct GuessFlight {
  number: u8,
  from: Bounds<Pixels>,
  to: Option<Bounds<Pixels>>,
  started: Option<Instant>,
}

pub struct MobileGuessGame {
  screen: Screen,
  transition: Option<Transition>,
  tick: u64,
  settings: Settings,
  settings_path: Option<std::path::PathBuf>,
  settings_return: Option<Screen>,
  flight: Option<GuessFlight>,
  win_started: Option<Instant>,
  candidate_numbers: Rc<RefCell<Vec<u8>>>,
  candidate_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
  chip_numbers: Rc<RefCell<Vec<Option<u8>>>>,
  chip_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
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
    let settings_path = default_settings_path();
    // Ignore real settings.json in tests.
    #[cfg(test)]
    let settings = Settings::default();
    #[cfg(not(test))]
    let settings = settings_path
      .as_deref()
      .map(Settings::load)
      .unwrap_or_default();
    i18n::apply(settings.language);
    match settings.theme {
      Some(ThemePref::Light) => Theme::change(ThemeMode::Light, None, cx),
      Some(ThemePref::Dark) => Theme::change(ThemeMode::Dark, None, cx),
      None => {}
    }

    let this = Self {
      screen: Screen::Difficulty,
      transition: None,
      tick: 0,
      settings,
      settings_path,
      settings_return: None,
      flight: None,
      win_started: None,
      candidate_numbers: Rc::new(RefCell::new(Vec::new())),
      candidate_bounds: Rc::new(RefCell::new(Vec::new())),
      chip_numbers: Rc::new(RefCell::new(Vec::new())),
      chip_bounds: Rc::new(RefCell::new(Vec::new())),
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
      if this.settings.theme.is_none() {
        Theme::sync_system_appearance(Some(window), cx);
        cx.notify();
      }
    })
    .detach();
    this
  }

  #[cfg(any(target_os = "ios", feature = "test-support"))]
  fn sync_ios_appearance(&self, dark: bool, cx: &mut Context<Self>) {
    if self.settings.theme.is_none() {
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
      Level::Easy => t!("play.start_easy").to_string(),
      Level::Medium => t!("play.start_medium").to_string(),
      Level::Hard => t!("play.start_hard").to_string(),
      Level::Extreme => t!("play.start_extreme").to_string(),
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

  // Restart the current game with the same bounds and attempt limit, keeping
  // the level key (so a custom game stays custom instead of falling back).
  fn replay(&mut self, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(cx);
      return;
    }
    if let Screen::Playing {
      level,
      level_key,
      state,
      message,
    } = &mut self.screen
    {
      let custom = level_key == "Custom";
      let fresh = state.restart();
      *message = if custom {
        t!("play.start_custom", min = fresh.min, max = fresh.max).to_string()
      } else {
        match *level {
          Level::Easy => t!("play.start_easy").to_string(),
          Level::Medium => t!("play.start_medium").to_string(),
          Level::Hard => t!("play.start_hard").to_string(),
          Level::Extreme => t!("play.start_extreme").to_string(),
        }
      };
      *state = fresh;
      cx.notify();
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
        GuessResult::OutOfRange => *message = t!("play.out_of_range").to_string(),
        GuessResult::Won { attempts } => {
          *message = t!("play.won_msg", number = number).to_string();
          self.stats.record_win(level_key, attempts);
          if let Some(path) = &self.stats_path {
            self.stats.save(path);
          }
          self.win_started = Some(Instant::now());
        }
        GuessResult::Lost { .. } => {
          *message = t!("loss.detail", secret = state.secret).to_string();
          self.stats.record_loss(level_key);
          if let Some(path) = &self.stats_path {
            self.stats.save(path);
          }
        }
        GuessResult::TooLow | GuessResult::TooHigh => {
          let dir = if number < state.secret {
            t!("play.dir_low").to_string()
          } else {
            t!("play.dir_high").to_string()
          };
          let suffix = match state.proximity() {
            Proximity::Hot => t!("play.hot_suffix").to_string(),
            Proximity::Warm => t!("play.warm_suffix").to_string(),
            _ => t!("play.cold_suffix").to_string(),
          };
          *message = t!(
            "play.feedback",
            number = number,
            dir = dir.as_str(),
            suffix = suffix.as_str()
          )
          .to_string();
        }
      }
    }
    cx.notify();
  }

  fn difficulty_button(palette: GuiPalette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
    pill_button("menu-btn", t!("nav.difficulty").to_string(), palette)
      .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx)))
  }

  fn settings_button(palette: GuiPalette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
    div()
      .id("settings-btn")
      .px(px(6.0))
      .text_size(px(34.0))
      .line_height(px(36.0))
      .text_color(rgb(palette.foreground))
      .cursor_pointer()
      .active(|s| s.text_color(rgb(palette.accent)))
      .child("⚙")
      .on_click(cx.listener(|this, _, _, cx| {
        this.open_settings(cx);
      }))
  }

  fn open_settings(&mut self, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(cx);
    }
    if !matches!(self.screen, Screen::Settings) {
      self.settings_return = Some(self.screen.clone());
    }
    self.begin_transition(Screen::Settings, cx);
  }

  fn close_settings(&mut self, cx: &mut Context<Self>) {
    let target = self.settings_return.take().unwrap_or(Screen::Difficulty);
    self.begin_transition(target, cx);
  }

  fn persist_settings(&self) {
    if let Some(path) = &self.settings_path {
      self.settings.save(path);
    }
  }

  fn set_language(&mut self, language: Option<Lang>, cx: &mut Context<Self>) {
    self.settings.language = language;
    self.persist_settings();
    i18n::apply(language);
    cx.notify();
  }

  fn set_theme(&mut self, theme: Option<ThemePref>, window: &mut Window, cx: &mut Context<Self>) {
    self.settings.theme = theme;
    self.persist_settings();
    match theme {
      Some(ThemePref::Light) => Theme::change(ThemeMode::Light, None, cx),
      Some(ThemePref::Dark) => Theme::change(ThemeMode::Dark, None, cx),
      None => Theme::sync_system_appearance(Some(window), cx),
    }
    cx.notify();
  }

  fn render_screen(
    &self,
    screen: &Screen,
    palette: GuiPalette,
    cx: &mut Context<Self>,
    fade: ScreenFade,
  ) -> gpui::AnyElement {
    match screen {
      Screen::Difficulty => self.render_menu(palette, cx, fade),
      Screen::Playing {
        level,
        state,
        message,
        ..
      } => self.render_playing(palette, *level, state, message, cx, fade),
      Screen::Stats => self.render_stats(palette, cx),
      Screen::CustomSetup {
        min,
        max,
        max_attempts,
      } => self.render_custom_setup(palette, *min, *max, *max_attempts, cx),
      Screen::Settings => self.render_settings(palette, cx),
    }
  }

  fn render_transition(
    &self,
    trans: &Transition,
    w: f32,
    h: f32,
    palette: GuiPalette,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let morph = matches!(
      (&self.screen, &trans.target),
      (Screen::Difficulty, Screen::Playing { .. }) | (Screen::Playing { .. }, Screen::Difficulty)
    );
    if !morph {
      let source = div()
        .size_full()
        .flex()
        .flex_col()
        .child(self.render_screen(&self.screen, palette, cx, ScreenFade::None))
        .with_animation("m-trans-fade-out", content_out_anim(), |el, d| {
          el.opacity(1.0 - d)
        });
      let destination = div()
        .size_full()
        .flex()
        .flex_col()
        .child(self.render_screen(&trans.target, palette, cx, ScreenFade::None))
        .with_animation("m-trans-fade-in", content_in_anim(), |el, d| el.opacity(d));
      return div()
        .relative()
        .flex_1()
        .w_full()
        .overflow_hidden()
        .child(source)
        .child(
          div()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .left_0()
            .child(destination),
        )
        .into_any_element();
    }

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
                  .font_family(MONO_FONT)
                  .text_base()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.foreground))
                  .child(mode.level.label()),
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
                  .text_color(rgb(if extreme { palette.hot } else { palette.accent }))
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
      .child(Self::settings_button(palette, cx));
    let toggle = match fade {
      ScreenFade::None => toggle.into_any_element(),
      ScreenFade::Out => toggle
        .with_animation("menu-toggle-out", content_out_anim(), |el, d| {
          el.opacity(1.0 - d)
        })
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
          .child(t!("menu.wordmark_top").to_string()),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_size(px(38.0))
          .line_height(px(38.0))
          .text_color(rgb(palette.accent))
          .mb(px(8.0))
          .child(t!("menu.wordmark_bottom").to_string()),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .text_color(rgb(palette.muted))
          .mb(px(20.0))
          .child(t!("menu.tagline").to_string()),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.accent))
          .mb(px(12.0))
          .child(t!("menu.select_difficulty").to_string()),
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
              .child(t!("menu.custom_short").to_string())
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
              .child(t!("menu.stats_compact", count = self.stats.current_streak).to_string())
              .on_click(cx.listener(|this, _, _, cx| {
                this.begin_transition(Screen::Stats, cx);
              })),
          ),
      );
    let content = match fade {
      ScreenFade::None => content.into_any_element(),
      ScreenFade::Out => content
        .with_animation("menu-content-out", content_out_anim(), |el, d| {
          el.opacity(1.0 - d)
        })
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
        .h(px(MODE_PILL_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgba(accent_soft(palette.accent)))
        .border_1()
        .border_color(rgb(palette.accent))
        .font_family(MONO_FONT)
        .text_xs()
        .text_color(rgb(palette.accent))
        .child(hint.clone())
        .into_any_element()
    } else {
      div()
        .id("mobile-hint")
        .px(px(10.0))
        .h(px(MODE_PILL_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgba(border_subtle(palette.muted)))
        .font_family(MONO_FONT)
        .text_xs()
        .text_color(rgb(palette.muted))
        .child(t!("play.hint").to_string())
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
          .h(px(MODE_PILL_HEIGHT))
          .flex()
          .items_center()
          .justify_center()
          .rounded_full()
          .bg(rgba(accent_soft(palette.accent)))
          .border_1()
          .border_color(rgba(border_subtle(palette.accent)))
          .font_family(MONO_FONT)
          .text_xs()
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
          .child(t!("play.too_low").to_string()),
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
          .child(t!("play.too_high").to_string()),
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
          .child(t!("play.guesses").to_string()),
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
          .child(t!("play.range").to_string()),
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
      .child(Self::settings_button(palette, cx));

    let numberline_card = self.render_numberline(palette, state);
    let candidates_panel = self.render_candidates_panel(palette, state, cx);

    let mut page = div().relative().flex_1().min_h_0().w_full().child(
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
      page = page.child(self.render_win_modal(palette, state, cx));
    }
    if state.lost() {
      page = page.child(self.render_loss_modal(palette, state, cx));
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

  fn start_custom_game(
    &mut self,
    min: u8,
    max: u8,
    max_attempts: Option<usize>,
    cx: &mut Context<Self>,
  ) {
    let state = GameState::new_custom(min, max, max_attempts);
    self.transition = None;
    self.screen = Screen::Playing {
      level: Level::Hard,
      level_key: "Custom".to_string(),
      state,
      message: t!("play.start_custom", min = min, max = max).to_string(),
    };
    cx.notify();
  }

  fn render_stats(&self, palette: GuiPalette, cx: &mut Context<Self>) -> gpui::AnyElement {
    let mut entries: Vec<(String, String)> = Level::ALL
      .iter()
      .map(|level| (level.stat_key().to_string(), level.label()))
      .collect();
    entries.push(("Custom".to_string(), t!("level.custom").to_string()));

    let mut rows = Vec::new();
    for (name, label) in &entries {
      let s = self.stats.by_level.get(name).cloned().unwrap_or_default();
      let untouched = s.games_played == 0;
      let label_color = if untouched {
        palette.muted
      } else {
        palette.accent
      };
      let value_color = if untouched {
        palette.muted
      } else {
        palette.foreground
      };

      let value: gpui::AnyElement = if untouched {
        div()
          .text_color(rgb(value_color))
          .child("—")
          .into_any_element()
      } else {
        let token = |kind: StatEmoji, text: String| {
          div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(stat_emoji(kind, 14.0))
            .child(text)
        };
        let best = s
          .best_attempts
          .map(|b| b.to_string())
          .unwrap_or_else(|| "—".to_string());
        div()
          .flex()
          .items_center()
          .gap(px(6.0))
          .text_color(rgb(value_color))
          .child(token(StatEmoji::Wins, s.games_won.to_string()))
          .child(token(StatEmoji::Played, s.games_played.to_string()))
          .child("·")
          .child(token(StatEmoji::Rate, format!("{}%", s.win_rate_pct())))
          .child("·")
          .child(token(StatEmoji::Best, best))
          .into_any_element()
      };

      rows.push(
        div()
          .w_full()
          .flex()
          .justify_between()
          .items_center()
          .gap(px(8.0))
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
              .text_color(rgb(label_color))
              .child(label.clone()),
          )
          .child(value),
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
              .child(t!("stats.title").to_string()),
          )
          .child(
            div()
              .font_family(MONO_FONT)
              .text_xs()
              .text_color(rgb(palette.foreground))
              .child(format!(
                "{} · {}",
                t!("stats.current_streak", count = self.stats.current_streak),
                t!("stats.best_streak", count = self.stats.best_streak)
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
                  .child(t!("common.back").to_string())
                  .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx))),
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
                  .child(t!("stats.reset_short").to_string())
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

  fn render_settings(&self, palette: GuiPalette, cx: &mut Context<Self>) -> gpui::AnyElement {
    let option_style = |label: String, selected: bool| {
      div()
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if selected {
          rgb(palette.accent)
        } else {
          rgba(border_subtle(palette.muted))
        })
        .bg(if selected {
          rgba(accent_soft(palette.accent))
        } else {
          rgb(palette.surface)
        })
        .font_family(MONO_FONT)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(if selected {
          palette.accent
        } else {
          palette.foreground
        }))
        .child(label)
    };
    let section_label = |label: String| {
      div()
        .font_family(MONO_FONT)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.muted))
        .child(label)
    };

    let language_row = div()
      .w_full()
      .flex()
      .flex_col()
      .gap(px(6.0))
      .child(section_label(t!("settings.language").to_string()))
      .child(
        div()
          .flex()
          .flex_wrap()
          .gap(px(8.0))
          .child(
            option_style(
              t!("settings.follow_system").to_string(),
              self.settings.language.is_none(),
            )
            .id("m-lang-follow")
            .on_click(cx.listener(|this, _, _, cx| this.set_language(None, cx))),
          )
          .child(
            option_style(
              Lang::En.label().to_string(),
              self.settings.language == Some(Lang::En),
            )
            .id("m-lang-en")
            .on_click(cx.listener(|this, _, _, cx| this.set_language(Some(Lang::En), cx))),
          )
          .child(
            option_style(
              Lang::Uk.label().to_string(),
              self.settings.language == Some(Lang::Uk),
            )
            .id("m-lang-uk")
            .on_click(cx.listener(|this, _, _, cx| this.set_language(Some(Lang::Uk), cx))),
          ),
      );

    let theme_row = div()
      .w_full()
      .flex()
      .flex_col()
      .gap(px(6.0))
      .child(section_label(t!("settings.theme").to_string()))
      .child(
        div()
          .flex()
          .flex_wrap()
          .gap(px(8.0))
          .child(
            option_style(
              t!("settings.follow_system").to_string(),
              self.settings.theme.is_none(),
            )
            .id("m-theme-follow")
            .on_click(cx.listener(|this, _, window, cx| this.set_theme(None, window, cx))),
          )
          .child(
            option_style(
              t!("settings.theme_dark").to_string(),
              self.settings.theme == Some(ThemePref::Dark),
            )
            .id("m-theme-dark")
            .on_click(
              cx.listener(|this, _, window, cx| this.set_theme(Some(ThemePref::Dark), window, cx)),
            ),
          )
          .child(
            option_style(
              t!("settings.theme_light").to_string(),
              self.settings.theme == Some(ThemePref::Light),
            )
            .id("m-theme-light")
            .on_click(
              cx.listener(|this, _, window, cx| this.set_theme(Some(ThemePref::Light), window, cx)),
            ),
          ),
      );

    let back = div()
      .id("m-settings-back")
      .px(px(14.0))
      .py(px(8.0))
      .rounded(px(8.0))
      .bg(rgb(palette.accent))
      .font_family(MONO_FONT)
      .text_xs()
      .font_weight(FontWeight::BOLD)
      .text_color(rgb(palette.background))
      .child(t!("common.back").to_string())
      .on_click(cx.listener(|this, _, _, cx| this.close_settings(cx)));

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
          .gap(px(12.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_base()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child(t!("settings.title").to_string()),
          )
          .child(language_row)
          .child(theme_row)
          .child(div().flex().child(back)),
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
      .unwrap_or_else(|| t!("common.unlimited").to_string());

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
              .child(t!("custom.title").to_string()),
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
              .child(format!("{}: {min}", t!("custom.min")))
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
              .child(format!("{}: {max}", t!("custom.max")))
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
              .child(format!("{}: {tries_label}", t!("custom.tries")))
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
                  .child(t!("custom.start_short").to_string())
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
                  .child(t!("common.back").to_string())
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
      .h(px(24.0))
      .flex()
      .flex_wrap()
      .items_center()
      .gap(px(6.0));
    let mut chip_numbers: Vec<Option<u8>> = Vec::new();
    if state.guesses.is_empty() {
      chip_numbers.push(None);
      chips = chips.child(
        div()
          .text_xs()
          .text_color(rgb(palette.muted))
          .child(t!("numberline.empty").to_string()),
      );
    } else {
      if truncated {
        chip_numbers.push(None);
        chips = chips.child(div().text_xs().text_color(rgb(palette.muted)).child("…"));
      }
      for &g in state.guesses.iter().take(shown).rev() {
        chip_numbers.push(Some(g));
        let hidden = self.flight.as_ref().is_some_and(|f| f.number == g);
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
              rgb(palette.win)
            } else {
              rgba(border_strong(palette.accent))
            })
            .bg(rgb(palette.surface))
            .font_family(MONO_FONT)
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(color))
            .opacity(if hidden { 0.0 } else { 1.0 })
            .child(format!("{g} {arrow}")),
        );
      }
    }

    *self.chip_numbers.borrow_mut() = chip_numbers;
    let chip_bounds = self.chip_bounds.clone();
    let chips = chips.on_children_prepainted(move |children, _, _| {
      *chip_bounds.borrow_mut() = children;
    });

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
              .child(
                div()
                  .text_color(rgb(palette.muted))
                  .child(t!("numberline.active_range").to_string()),
              )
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
              .child(t!("numberline.narrowed", pct = state.narrowed_pct()).to_string()),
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
      t!("candidates.options").to_string()
    } else {
      t!("candidates.random", count = buttons.len(), max = state.max).to_string()
    };

    let won = state.won();
    let over = won || state.lost();
    *self.candidate_numbers.borrow_mut() = buttons.to_vec();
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
          rgb(palette.win)
        } else {
          rgba(border_strong(palette.accent))
        })
        .bg(if is_winner {
          rgba(with_alpha(palette.win, 0x2E))
        } else {
          rgb(palette.surface)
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
          .on_click(cx.listener(move |this, _, _, cx| {
            let from = {
              let numbers = this.candidate_numbers.borrow();
              numbers
                .iter()
                .position(|n| *n == number)
                .and_then(|index| this.candidate_bounds.borrow().get(index).copied())
            };
            let was_transitioning = this.transition.is_some();
            this.guess(number, cx);
            let still_playing = matches!(
              &this.screen,
              Screen::Playing { state, .. } if !state.won() && !state.lost()
            );
            if let Some(from) = from
              && still_playing
              && !was_transitioning
              && !cx.reduce_motion()
            {
              this.flight = Some(GuessFlight {
                number,
                from,
                to: None,
                started: Some(Instant::now()),
              });
              cx.notify();
            }
          }))
      };
      grid = grid.child(btn);
    }

    let candidate_bounds = self.candidate_bounds.clone();
    let grid = grid.on_children_prepainted(move |children, _, _| {
      *candidate_bounds.borrow_mut() = children;
    });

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
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> gpui::AnyElement {
    let fanfare = if cx.reduce_motion() {
      1.0
    } else {
      self
        .win_started
        .map(|start| {
          (start.elapsed().as_secs_f32() % FANFARE_DURATION.as_secs_f32())
            / FANFARE_DURATION.as_secs_f32()
        })
        .unwrap_or(0.0)
    };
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
      .child(fanfare_canvas(palette, fanfare))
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
              .child(t!("win.badge").to_string()),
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
              .child(t!("win.detail", attempts = state.attempts).to_string()),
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
                  .child(t!("common.play_again").to_string())
                  .on_click(cx.listener(move |this, _, _, cx| this.replay(cx))),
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
                  .child(t!("common.change_difficulty").to_string())
                  .on_click(cx.listener(|this, _, _, cx| this.show_menu(cx))),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_loss_modal(
    &self,
    palette: GuiPalette,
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
              .child(t!("loss.badge").to_string()),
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
              .child(t!("loss.detail", secret = state.secret).to_string()),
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
                  .child(t!("common.play_again").to_string())
                  .on_click(cx.listener(move |this, _, _, cx| this.replay(cx))),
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
                  .child(t!("common.change_difficulty").to_string())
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

  fn render_guess_flight(
    &self,
    palette: GuiPalette,
    flight: &GuessFlight,
    to: &Bounds<Pixels>,
  ) -> gpui::AnyElement {
    let from = flight.from;
    let to = *to;
    let number = flight.number;
    let fx = f32::from(from.origin.x);
    let fy = f32::from(from.origin.y);
    let fw = f32::from(from.size.width);
    let fh = f32::from(from.size.height);
    let tx = f32::from(to.origin.x);
    let ty = f32::from(to.origin.y);
    let tw = f32::from(to.size.width);
    let th = f32::from(to.size.height);
    div()
      .id("guess-flight")
      .absolute()
      .left(px(fx))
      .top(px(fy))
      .w(px(fw))
      .h(px(fh))
      .rounded(px(12.0))
      .bg(rgb(palette.surface))
      .border_1()
      .border_color(rgba(border_strong(palette.accent)))
      .flex()
      .items_center()
      .justify_center()
      .overflow_hidden()
      .font_family(MONO_FONT)
      .text_base()
      .font_weight(FontWeight::EXTRA_BOLD)
      .text_color(rgb(palette.foreground))
      .child(number.to_string())
      .with_animation(
        "guess-flight",
        gpui::Animation::new(FLIGHT_DURATION).with_easing(ease_in_out),
        move |el, d| {
          let w = fw + (tw - fw) * d;
          let h = fh + (th - fh) * d;
          let radius = 12.0 + (th * 0.5 - 12.0) * d;
          el.left(px(fx + (tx - fx) * d))
            .top(px(fy + (ty - fy) * d))
            .w(px(w))
            .h(px(h))
            .rounded(px(radius))
            .opacity(1.0 - d * d)
        },
      )
      .into_any_element()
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

    if let Some(flight) = &mut self.flight
      && flight.to.is_none()
      && !cx.reduce_motion()
    {
      let numbers = self.chip_numbers.borrow();
      let bounds = self.chip_bounds.borrow();
      if let Some(index) = numbers.iter().position(|n| *n == Some(flight.number))
        && let Some(bound) = bounds.get(index)
      {
        flight.to = Some(*bound);
      }
    }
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
      None => self.render_screen(&self.screen, palette, cx, ScreenFade::None),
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

    if self.flight.is_some() && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        let done = this
          .flight
          .as_ref()
          .is_some_and(|f| f.started.is_some_and(|s| s.elapsed() >= FLIGHT_DURATION));
        if done {
          this.flight = None;
        }
        cx.notify();
      });
    }

    let mut app = div()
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

    if let Some(flight) = &self.flight
      && let Some(to) = &flight.to
    {
      app = app.child(self.render_guess_flight(palette, flight, to));
    }

    app
  }
}

fn pill_button(id: &'static str, label: String, palette: GuiPalette) -> gpui::Stateful<gpui::Div> {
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
  gpui::Animation::new(TRANSITION_DURATION).with_easing(|d| ease_in_out((d / 0.6).min(1.0)))
}

fn content_in_anim() -> gpui::Animation {
  gpui::Animation::new(TRANSITION_DURATION).with_easing(|d| ease_in_out(((d - 0.6) / 0.4).max(0.0)))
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

fn fanfare_canvas(palette: GuiPalette, progress: f32) -> impl gpui::IntoElement {
  canvas(
    |_, _, _| {},
    move |bounds, _, window, _| {
      if progress >= 1.0 {
        return;
      }
      let w = f32::from(bounds.size.width);
      let h = f32::from(bounds.size.height);
      let cx = f32::from(bounds.origin.x) + w * 0.5;
      let cy = f32::from(bounds.origin.y) + h * 0.5;
      let reach = w.min(h) * 0.7;
      let colors = [
        palette.win,
        palette.accent,
        palette.cold,
        palette.warm,
        palette.hot,
      ];
      for ring in 0..2 {
        let start = ring as f32 * 0.12;
        let local = ((progress - start).max(0.0) / (1.0 - start)).min(1.0);
        if local <= 0.0 || local >= 1.0 {
          continue;
        }
        let alpha = ((1.0 - local) * 140.0) as u8;
        paint_circle_stroke(
          window,
          cx,
          cy,
          reach * (0.15 + local * 0.85),
          2.0,
          rgba(with_alpha(palette.win, alpha)).into(),
        );
      }
      for i in 0..28 {
        let angle = i as f32 * 2.399963;
        let speed = 0.55 + (i % 5) as f32 * 0.08;
        let x = cx + angle.cos() * speed * reach * progress;
        let y =
          cy + (angle.sin() * speed - 0.45) * reach * progress + reach * progress * progress * 0.9;
        let dot = (i % 3) as f32 * 2.0 + 3.0;
        let alpha = ((1.0 - progress) * 255.0) as u8;
        let color = colors[i % colors.len()];
        let dot_bounds = Bounds {
          origin: point(px(x), px(y)),
          size: size(px(dot), px(dot)),
        };
        window.paint_quad(
          fill(dot_bounds, rgba(with_alpha(color, alpha))).corner_radii(px(dot * 0.25)),
        );
      }
    },
  )
  .size_full()
  .absolute()
  .top_0()
  .left_0()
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
      game.update(cx, |game, _| {
        game.settings.theme = Some(super::ThemePref::Dark)
      });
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

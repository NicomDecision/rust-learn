use crate::game::{
  GameState, GuessDirection, GuessResult, Level, MODES, PlayerStats, default_stats_path,
};
use crate::i18n::{self, Lang};
use crate::settings::{Settings, ThemePref, default_settings_path};
use rust_i18n::t;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;
#[path = "gui_theme.rs"]
mod gui_theme;
use gpui_kit::{
  component::{
    TitleBar,
    theme::{Theme, ThemeMode},
  },
  *,
};
use gui_theme::{
  GuiPalette, StatEmoji, accent_soft, border_strong, border_subtle, stat_emoji, with_alpha,
};

const MONO_FONT: &str = if cfg!(target_os = "macos") {
  "Menlo"
} else {
  "monospace"
};
const TRANSITION_DURATION: std::time::Duration = std::time::Duration::from_millis(600);
const FLIGHT_DURATION: std::time::Duration = std::time::Duration::from_millis(280);
const FANFARE_DURATION: std::time::Duration = std::time::Duration::from_millis(1200);
// Matches gpui_component::TITLE_BAR_HEIGHT and render_playing layout metrics
// so the morphing ring lands directly on the guess ring.
const TITLE_BAR_HEIGHT: f32 = 34.0;
const GAME_RING_SIZE: f32 = 206.0;
const PLAY_TOP_PAD: f32 = 16.0;
const MODE_PILL_HEIGHT: f32 = 22.0;
const CONTENT_GAP: f32 = 14.0;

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

#[derive(Clone)]
enum Screen {
  Menu {
    selected: usize,
  },
  Playing {
    level: Level,
    level_key: String,
    state: GameState,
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

pub struct GuessGameApp {
  screen: Screen,
  transition: Option<Transition>,
  focus_handle: FocusHandle,
  tick: u64,
  win_selected: usize,
  confirm_quit: bool,
  stats: PlayerStats,
  stats_path: Option<std::path::PathBuf>,
  settings: Settings,
  settings_path: Option<std::path::PathBuf>,
  settings_return: Option<Screen>,
  flight: Option<GuessFlight>,
  win_started: Option<Instant>,
  candidate_numbers: Rc<RefCell<Vec<u8>>>,
  candidate_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
  chip_numbers: Rc<RefCell<Vec<Option<u8>>>>,
  chip_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}

impl GuessGameApp {
  pub fn new(initial_level: Option<Level>, window: &mut Window, cx: &mut Context<Self>) -> Self {
    cx.bind_keys(key_bindings());
    let stats_path = default_stats_path();
    let stats = stats_path
      .as_deref()
      .map(PlayerStats::load)
      .unwrap_or_default();
    let settings_path = default_settings_path();
    let settings = settings_path
      .as_deref()
      .map(Settings::load)
      .unwrap_or_default();
    i18n::apply(settings.language);
    match settings.theme {
      Some(ThemePref::Light) => Theme::change(ThemeMode::Light, None, cx),
      Some(ThemePref::Dark) => Theme::change(ThemeMode::Dark, None, cx),
      None => Theme::sync_system_appearance(Some(window), cx),
    }
    let screen = match initial_level {
      Some(level) => playing_screen(level),
      None => Screen::Menu { selected: 0 },
    };
    let focus_handle = cx.focus_handle();
    window.focus(&focus_handle, cx);
    cx.observe_window_appearance(window, |this, window, cx| {
      if this.settings.theme.is_none() {
        Theme::sync_system_appearance(Some(window), cx);
        cx.notify();
      }
    })
    .detach();

    Self {
      screen,
      transition: None,
      focus_handle,
      tick: 0,
      win_selected: 0,
      confirm_quit: false,
      stats,
      stats_path,
      settings,
      settings_path,
      settings_return: None,
      flight: None,
      win_started: None,
      candidate_numbers: Rc::new(RefCell::new(Vec::new())),
      candidate_bounds: Rc::new(RefCell::new(Vec::new())),
      chip_numbers: Rc::new(RefCell::new(Vec::new())),
      chip_bounds: Rc::new(RefCell::new(Vec::new())),
    }
  }

  fn start_game(&mut self, level: Level, window: &mut Window, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(window, cx);
      return;
    }
    let target = playing_screen(level);
    self.win_selected = 0;
    // Replaying from the win/loss modal refreshes the play screen in place;
    // only moving from the menu runs the radar morph.
    if matches!(self.screen, Screen::Playing { .. }) {
      self.screen = target;
      window.focus(&self.focus_handle, cx);
      cx.notify();
    } else {
      self.begin_transition(target, window, cx);
    }
  }

  // Restart the current game with the same bounds and attempt limit, keeping
  // the level key (so a custom game stays custom instead of falling back).
  fn replay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(window, cx);
      return;
    }
    if let Screen::Playing { state, .. } = &mut self.screen {
      *state = state.restart();
      self.win_selected = 0;
      window.focus(&self.focus_handle, cx);
      cx.notify();
    }
  }

  fn begin_transition(&mut self, target: Screen, window: &mut Window, cx: &mut Context<Self>) {
    if cx.reduce_motion() {
      self.screen = target;
    } else {
      self.transition = Some(Transition {
        started: std::time::Instant::now(),
        target,
      });
    }
    window.focus(&self.focus_handle, cx);
    cx.notify();
  }

  fn finish_transition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if let Some(trans) = self.transition.take() {
      self.screen = trans.target;
      window.focus(&self.focus_handle, cx);
      cx.notify();
    }
  }

  fn show_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(window, cx);
      return;
    }
    match self.screen {
      Screen::Playing { .. } => {
        self.begin_transition(Screen::Menu { selected: 0 }, window, cx);
      }
      Screen::Menu { .. } => {}
      Screen::Stats | Screen::CustomSetup { .. } | Screen::Settings => {
        self.begin_transition(Screen::Menu { selected: 0 }, window, cx);
      }
    }
  }

  fn guess(&mut self, number: u8, window: &mut Window, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(window, cx);
      return;
    }
    let Screen::Playing {
      level_key, state, ..
    } = &mut self.screen
    else {
      return;
    };
    if state.won() || state.lost() {
      return;
    }
    if state.max <= 10 && state.guesses.contains(&number) {
      return;
    }

    let result = state.guess(number);
    match result {
      GuessResult::Won { attempts } => {
        self.stats.record_win(level_key, attempts);
        if let Some(path) = &self.stats_path {
          self.stats.save(path);
        }
        self.win_started = Some(Instant::now());
      }
      GuessResult::Lost { .. } => {
        self.stats.record_loss(level_key);
        if let Some(path) = &self.stats_path {
          self.stats.save(path);
        }
      }
      _ => {}
    }
    cx.notify();
  }

  fn start_custom_game(
    &mut self,
    min: u8,
    max: u8,
    max_attempts: Option<usize>,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) {
    let state = GameState::new_custom(min, max, max_attempts);
    self.win_selected = 0;
    self.screen = Screen::Playing {
      level: Level::Hard,
      level_key: "Custom".to_string(),
      state,
    };
    window.focus(&self.focus_handle, cx);
    cx.notify();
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

  fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.transition.is_some() {
      self.finish_transition(window, cx);
    }
    if matches!(self.screen, Screen::Settings) {
      return;
    }
    self.settings_return = Some(self.screen.clone());
    self.begin_transition(Screen::Settings, window, cx);
  }

  fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let target = self
      .settings_return
      .take()
      .unwrap_or(Screen::Menu { selected: 0 });
    self.begin_transition(target, window, cx);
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

    if self.transition.is_some() {
      self.finish_transition(window, cx);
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
      Screen::Playing { state, .. } => {
        if state.won() || state.lost() {
          match key {
            "enter" => {
              if self.win_selected == 0 {
                self.replay(window, cx);
              } else {
                self.show_menu(window, cx);
              }
            }
            "y" | "r" => self.replay(window, cx),
            "n" => cx.quit(),
            _ => {}
          }
        } else {
          match key {
            "h" => self.trigger_hint(cx),
            "r" => self.replay(window, cx),
            "escape" => self.show_menu(window, cx),
            _ if state.max <= 10 => {
              if let Some(n) = key_to_easy_number(key) {
                self.guess(n, window, cx);
              }
            }
            _ => {}
          }
        }
      }
      Screen::Settings => {
        if key == "escape" {
          self.close_settings(window, cx);
        }
      }
      Screen::Stats | Screen::CustomSetup { .. } => {
        if key == "escape" {
          self.show_menu(window, cx);
        }
      }
    }
  }

  fn render_title_bar(&self, palette: GuiPalette, cx: &mut Context<Self>) -> TitleBar {
    let diff_fade = match (&self.screen, self.transition.as_ref().map(|t| &t.target)) {
      (Screen::Menu { .. }, Some(Screen::Playing { .. })) => Some(ScreenFade::In),
      (Screen::Playing { .. }, Some(Screen::Menu { .. })) => Some(ScreenFade::Out),
      (Screen::Playing { .. }, _) => Some(ScreenFade::None),
      _ => None,
    };
    let mut actions = div()
      .flex()
      .items_center()
      .gap(px(6.0))
      .pr(px(10.0))
      .flex_shrink_0();
    let title_pill = |id: &'static str| {
      div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(24.0))
        .px(px(10.0))
        .rounded_full()
        .border_1()
        .border_color(rgba(border_strong(palette.accent)))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .text_color(rgb(palette.foreground))
        .cursor_pointer()
        .hover(|s| s.bg(rgba(accent_soft(palette.accent))))
    };

    if let Some(fade) = diff_fade {
      let menu_btn = title_pill("menu-btn")
        .child(
          div()
            .font_family(MONO_FONT)
            .child(t!("nav.difficulty").to_string()),
        )
        .on_click(cx.listener(|this, _, window, cx| {
          this.show_menu(window, cx);
        }));
      let menu_btn = match fade {
        ScreenFade::None => menu_btn.into_any_element(),
        ScreenFade::Out => menu_btn
          .with_animation("title-menu-btn-out", content_out_anim(), |el, d| {
            el.opacity(1.0 - d)
          })
          .into_any_element(),
        ScreenFade::In => menu_btn
          .with_animation("title-menu-btn-in", content_in_anim(), |el, d| {
            el.opacity(d)
          })
          .into_any_element(),
      };
      actions = actions.child(menu_btn);
    }

    actions = actions.child(
      title_pill("settings-btn")
        .child(div().text_size(px(20.0)).line_height(px(20.0)).child("⚙"))
        .on_click(cx.listener(|this, _, window, cx| {
          this.open_settings(window, cx);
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

  fn render_screen(
    &self,
    screen: &Screen,
    palette: GuiPalette,
    fade: ScreenFade,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    match screen {
      Screen::Menu { selected } => self.render_menu(palette, *selected, cx, fade),
      Screen::Playing {
        level,
        level_key,
        state,
      } => self.render_playing(palette, *level, level_key, state, cx, fade),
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
  ) -> AnyElement {
    let morph = matches!(
      (&self.screen, &trans.target),
      (Screen::Menu { .. }, Screen::Playing { .. }) | (Screen::Playing { .. }, Screen::Menu { .. })
    );
    if !morph {
      let source = div()
        .size_full()
        .flex()
        .flex_col()
        .child(self.render_screen(&self.screen, palette, ScreenFade::None, cx))
        .with_animation("trans-fade-out", content_out_anim(), |el, d| {
          el.opacity(1.0 - d)
        });
      let destination = div()
        .size_full()
        .flex()
        .flex_col()
        .child(self.render_screen(&trans.target, palette, ScreenFade::None, cx))
        .with_animation("trans-fade-in", content_in_anim(), |el, d| el.opacity(d));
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
    let slot_y = PLAY_TOP_PAD + MODE_PILL_HEIGHT + CONTENT_GAP;
    let ring_cy = slot_y + ring_r;
    let (from_cy, to_cy) = if to_game {
      (radar_cy, ring_cy)
    } else {
      (ring_cy, radar_cy)
    };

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
        paint_radar_sweep(window, cx, cy, r, sweep_angle, sweep_color);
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

    let source = self.render_screen(&self.screen, palette, ScreenFade::Out, cx);
    let destination = self.render_screen(&trans.target, palette, ScreenFade::In, cx);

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
    selected: usize,
    cx: &mut Context<Self>,
    fade: ScreenFade,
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

        paint_radar_sweep(window, cx, cy, max_r, sweep_angle, sweep_color);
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
                  .font_family(MONO_FONT)
                  .text_base()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.foreground))
                  .child(mode.level.label()),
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
          .child(t!("menu.wordmark_top").to_string()),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .font_weight(FontWeight::EXTRA_BOLD)
          .text_size(px(44.0))
          .line_height(px(44.0))
          .text_color(rgb(palette.accent))
          .mb(px(10.0))
          .child(t!("menu.wordmark_bottom").to_string()),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .text_color(rgb(palette.muted))
          .mb(px(22.0))
          .child(t!("menu.tagline").to_string()),
      )
      .child(
        div()
          .font_family(MONO_FONT)
          .text_xs()
          .font_weight(FontWeight::BOLD)
          .text_color(rgb(palette.accent))
          .mb(px(14.0))
          .child(t!("menu.select_difficulty").to_string()),
      )
      .child(cards)
      .child(
        div()
          .flex()
          .gap(px(12.0))
          .mt(px(14.0))
          .child(
            div()
              .id("menu-custom")
              .cursor_pointer()
              .px(px(16.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .border_1()
              .border_color(rgba(border_subtle(palette.muted)))
              .hover(|s| s.border_color(rgb(palette.accent)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child(t!("menu.custom").to_string())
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
              .id("menu-stats")
              .cursor_pointer()
              .px(px(16.0))
              .py(px(8.0))
              .rounded(px(8.0))
              .bg(rgb(palette.surface))
              .border_1()
              .border_color(rgba(border_subtle(palette.muted)))
              .hover(|s| s.border_color(rgb(palette.accent)))
              .font_family(MONO_FONT)
              .text_xs()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.foreground))
              .child(t!("menu.stats", count = self.stats.current_streak).to_string())
              .on_click(cx.listener(|this, _, window, cx| {
                this.begin_transition(Screen::Stats, window, cx);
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
      .px(px(20.0))
      .py(px(24.0))
      .children(radar)
      .child(content)
      .into_any_element()
  }

  fn render_playing(
    &self,
    palette: GuiPalette,
    level: Level,
    level_key: &str,
    state: &GameState,
    cx: &mut Context<Self>,
    fade: ScreenFade,
  ) -> AnyElement {
    let proximity = state.proximity();
    let prox_color = palette.proximity_color(proximity);
    let last_dir = state.last_direction();
    let is_low_active = last_dir == Some(GuessDirection::Low);
    let is_high_active = last_dir == Some(GuessDirection::High);

    let mode_label = if level_key == "Custom" {
      t!("play.custom_pill", min = state.min, max = state.max).to_string()
    } else {
      level.pill_label()
    };
    let hint_chip = if let Some(hint) = &state.hint_text {
      div()
        .px(px(10.0))
        .h(px(MODE_PILL_HEIGHT))
        .flex()
        .items_center()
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
        .id("btn-hint")
        .cursor_pointer()
        .px(px(10.0))
        .h(px(MODE_PILL_HEIGHT))
        .flex()
        .items_center()
        .rounded_full()
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgba(border_subtle(palette.muted)))
        .hover(|s| s.border_color(rgb(palette.accent)))
        .font_family(MONO_FONT)
        .text_xs()
        .text_color(rgb(palette.muted))
        .child(t!("play.hint_button").to_string())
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
          .rounded_full()
          .bg(rgba(accent_soft(palette.accent)))
          .border_1()
          .border_color(rgba(border_subtle(palette.accent)))
          .font_family(MONO_FONT)
          .text_xs()
          .text_color(rgb(palette.accent))
          .child(mode_label),
      )
      .child(hint_chip);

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
          .child(t!("play.too_low").to_string()),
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
      .gap(px(20.0))
      .child(dir_low)
      .child(pulse_ring)
      .child(dir_high);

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
        .px(px(20.0))
        .py(px(PLAY_TOP_PAD))
        .child(
          div()
            .w_full()
            .max_w(px(660.0))
            .flex()
            .flex_col()
            .gap(px(CONTENT_GAP))
            .child(mode_pill)
            .child(proximity_zone)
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

  fn render_stats(&self, palette: GuiPalette, cx: &mut Context<Self>) -> AnyElement {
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

      let value: AnyElement = if untouched {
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
      .px(px(20.0))
      .child(
        div()
          .w_full()
          .max_w(px(480.0))
          .flex()
          .flex_col()
          .gap(px(12.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_lg()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child(t!("stats.title").to_string()),
          )
          .child(
            div()
              .flex()
              .gap(px(12.0))
              .font_family(MONO_FONT)
              .text_xs()
              .text_color(rgb(palette.foreground))
              .child(t!("stats.current_streak", count = self.stats.current_streak).to_string())
              .child("·")
              .child(t!("stats.best_streak", count = self.stats.best_streak).to_string()),
          )
          .children(rows)
          .child(
            div()
              .flex()
              .gap(px(10.0))
              .mt(px(8.0))
              .child(
                div()
                  .id("stats-back")
                  .cursor_pointer()
                  .px(px(16.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.accent))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.background))
                  .child(t!("common.back").to_string())
                  .on_click(cx.listener(|this, _, window, cx| {
                    this.show_menu(window, cx);
                  })),
              )
              .child(
                div()
                  .id("stats-reset")
                  .cursor_pointer()
                  .px(px(16.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.surface))
                  .border_1()
                  .border_color(rgba(border_subtle(palette.muted)))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .text_color(rgb(palette.muted))
                  .child(t!("stats.reset").to_string())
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
  ) -> AnyElement {
    type StepperAction = Box<dyn Fn(&mut GuessGameApp, &mut Context<GuessGameApp>)>;
    let stepper = |id_dec: &'static str,
                   id_inc: &'static str,
                   label: String,
                   val: String,
                   on_dec: StepperAction,
                   on_inc: StepperAction| {
      div()
        .flex()
        .justify_between()
        .items_center()
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(8.0))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgba(border_subtle(palette.muted)))
        .font_family(MONO_FONT)
        .text_xs()
        .child(div().text_color(rgb(palette.muted)).child(label))
        .child(
          div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
              div()
                .id(id_dec)
                .cursor_pointer()
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(rgb(palette.background))
                .text_color(rgb(palette.foreground))
                .child("-")
                .on_click(cx.listener(move |this, _, _, cx| {
                  on_dec(this, cx);
                })),
            )
            .child(
              div()
                .min_w(px(56.0))
                .flex()
                .justify_center()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(palette.accent))
                .child(val),
            )
            .child(
              div()
                .id(id_inc)
                .cursor_pointer()
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(rgb(palette.background))
                .text_color(rgb(palette.foreground))
                .child("+")
                .on_click(cx.listener(move |this, _, _, cx| {
                  on_inc(this, cx);
                })),
            ),
        )
    };

    let tries_label = max_attempts
      .map(|a| a.to_string())
      .unwrap_or_else(|| t!("common.unlimited").to_string());

    div()
      .flex_1()
      .w_full()
      .flex()
      .items_center()
      .justify_center()
      .px(px(20.0))
      .child(
        div()
          .w_full()
          .max_w(px(420.0))
          .flex()
          .flex_col()
          .gap(px(12.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_lg()
              .font_weight(FontWeight::BOLD)
              .text_color(rgb(palette.accent))
              .child(t!("custom.title").to_string()),
          )
          .child(stepper(
            "min-dec",
            "min-inc",
            t!("custom.min").to_string(),
            min.to_string(),
            Box::new(|this, cx| {
              if let Screen::CustomSetup { min, .. } = &mut this.screen {
                *min = min.saturating_sub(5).max(1);
                cx.notify();
              }
            }),
            Box::new(|this, cx| {
              if let Screen::CustomSetup { min, max, .. } = &mut this.screen {
                *min = (*min + 5).min(max.saturating_sub(1));
                cx.notify();
              }
            }),
          ))
          .child(stepper(
            "max-dec",
            "max-inc",
            t!("custom.max").to_string(),
            max.to_string(),
            Box::new(|this, cx| {
              if let Screen::CustomSetup { min, max, .. } = &mut this.screen {
                *max = max.saturating_sub(10).max(min.saturating_add(1));
                cx.notify();
              }
            }),
            Box::new(|this, cx| {
              if let Screen::CustomSetup { max, .. } = &mut this.screen {
                *max = (*max + 10).min(250);
                cx.notify();
              }
            }),
          ))
          .child(stepper(
            "tries-dec",
            "tries-inc",
            t!("custom.tries").to_string(),
            tries_label,
            Box::new(|this, cx| {
              if let Screen::CustomSetup { max_attempts, .. } = &mut this.screen {
                *max_attempts = match *max_attempts {
                  Some(n) if n > 1 => Some(n - 1),
                  Some(_) => None,
                  None => Some(20),
                };
                cx.notify();
              }
            }),
            Box::new(|this, cx| {
              if let Screen::CustomSetup { max_attempts, .. } = &mut this.screen {
                *max_attempts = match *max_attempts {
                  Some(n) => Some((n + 1).min(50)),
                  None => Some(1),
                };
                cx.notify();
              }
            }),
          ))
          .child(
            div()
              .flex()
              .gap(px(10.0))
              .mt(px(8.0))
              .child(
                div()
                  .id("custom-start")
                  .cursor_pointer()
                  .px(px(16.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.accent))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .font_weight(FontWeight::BOLD)
                  .text_color(rgb(palette.background))
                  .child(t!("custom.start").to_string())
                  .on_click(cx.listener(move |this, _, window, cx| {
                    this.start_custom_game(min, max, max_attempts, window, cx);
                  })),
              )
              .child(
                div()
                  .id("custom-back")
                  .cursor_pointer()
                  .px(px(16.0))
                  .py(px(8.0))
                  .rounded(px(8.0))
                  .bg(rgb(palette.surface))
                  .border_1()
                  .border_color(rgba(border_subtle(palette.muted)))
                  .font_family(MONO_FONT)
                  .text_xs()
                  .text_color(rgb(palette.muted))
                  .child(t!("common.back").to_string())
                  .on_click(cx.listener(|this, _, window, cx| {
                    this.show_menu(window, cx);
                  })),
              ),
          ),
      )
      .into_any_element()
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
      for &g in state.guesses.iter().rev() {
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
  ) -> AnyElement {
    let buttons = state.current_buttons();
    let label = if state.max <= 10 {
      t!("candidates.options").to_string()
    } else {
      t!("candidates.random", count = buttons.len(), max = state.max).to_string()
    };

    let won = state.won();
    let lost = state.lost();
    let over = won || lost;
    *self.candidate_numbers.borrow_mut() = buttons.to_vec();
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
          rgb(palette.win)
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
            let from = {
              let numbers = this.candidate_numbers.borrow();
              numbers
                .iter()
                .position(|n| *n == number)
                .and_then(|index| this.candidate_bounds.borrow().get(index).copied())
            };
            let was_transitioning = this.transition.is_some();
            this.guess(number, window, cx);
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
    state: &GameState,
    cx: &mut Context<Self>,
  ) -> AnyElement {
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
      .child(fanfare_canvas(palette, fanfare))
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
              .child(t!("win.badge").to_string()),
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
                  .child(t!("common.play_again").to_string())
                  .on_click(cx.listener(move |this, _, window, cx| {
                    this.replay(window, cx);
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
                  .child(t!("common.change_difficulty").to_string())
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
              .child(t!("loss.badge").to_string()),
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
                  .child(t!("common.play_again").to_string())
                  .on_click(cx.listener(move |this, _, window, cx| {
                    this.replay(window, cx);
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
                  .child(t!("common.change_difficulty").to_string())
                  .on_click(cx.listener(|this, _, window, cx| {
                    this.show_menu(window, cx);
                  })),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_settings(&self, palette: GuiPalette, cx: &mut Context<Self>) -> AnyElement {
    let option_style = |label: String, selected: bool| {
      div()
        .cursor_pointer()
        .px(px(14.0))
        .py(px(8.0))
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
            .id("lang-follow")
            .on_click(cx.listener(|this, _, _, cx| this.set_language(None, cx))),
          )
          .child(
            option_style(
              Lang::En.label().to_string(),
              self.settings.language == Some(Lang::En),
            )
            .id("lang-en")
            .on_click(cx.listener(|this, _, _, cx| this.set_language(Some(Lang::En), cx))),
          )
          .child(
            option_style(
              Lang::Uk.label().to_string(),
              self.settings.language == Some(Lang::Uk),
            )
            .id("lang-uk")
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
            .id("theme-follow")
            .on_click(cx.listener(|this, _, window, cx| this.set_theme(None, window, cx))),
          )
          .child(
            option_style(
              t!("settings.theme_dark").to_string(),
              self.settings.theme == Some(ThemePref::Dark),
            )
            .id("theme-dark")
            .on_click(
              cx.listener(|this, _, window, cx| this.set_theme(Some(ThemePref::Dark), window, cx)),
            ),
          )
          .child(
            option_style(
              t!("settings.theme_light").to_string(),
              self.settings.theme == Some(ThemePref::Light),
            )
            .id("theme-light")
            .on_click(
              cx.listener(|this, _, window, cx| this.set_theme(Some(ThemePref::Light), window, cx)),
            ),
          ),
      );

    let back = div()
      .id("settings-back")
      .cursor_pointer()
      .px(px(16.0))
      .py(px(8.0))
      .rounded(px(8.0))
      .bg(rgb(palette.accent))
      .font_family(MONO_FONT)
      .text_xs()
      .font_weight(FontWeight::BOLD)
      .text_color(rgb(palette.background))
      .child(t!("common.back").to_string())
      .on_click(cx.listener(|this, _, window, cx| {
        this.close_settings(window, cx);
      }));

    div()
      .flex_1()
      .w_full()
      .flex()
      .items_center()
      .justify_center()
      .px(px(20.0))
      .child(
        div()
          .w_full()
          .max_w(px(480.0))
          .flex()
          .flex_col()
          .gap(px(14.0))
          .child(
            div()
              .font_family(MONO_FONT)
              .text_lg()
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
              .child(t!("quit.title").to_string()),
          )
          .child(
            div()
              .text_sm()
              .text_color(rgb(palette.muted))
              .mb(px(6.0))
              .child(t!("quit.body").to_string()),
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
                  .child(t!("common.cancel").to_string())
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
                  .child(t!("common.quit").to_string())
                  .on_click(cx.listener(|_, _, _, cx| cx.quit())),
              ),
          ),
      )
      .into_any_element()
  }

  fn render_guess_flight(
    &self,
    palette: GuiPalette,
    flight: &GuessFlight,
    to: &Bounds<Pixels>,
  ) -> AnyElement {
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
        Animation::new(FLIGHT_DURATION).with_easing(ease_in_out),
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

impl Focusable for GuessGameApp {
  fn focus_handle(&self, _: &App) -> FocusHandle {
    self.focus_handle.clone()
  }
}

impl Render for GuessGameApp {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let radar_visible = matches!(self.screen, Screen::Menu { .. })
      || self
        .transition
        .as_ref()
        .is_some_and(|t| matches!(t.target, Screen::Menu { .. }));
    let animate = radar_visible
      || matches!(&self.screen, Screen::Playing { state, .. } if state.won() || state.lost());
    if animate && !cx.reduce_motion() {
      cx.on_next_frame(window, |this, _, cx| {
        this.tick = this.tick.wrapping_add(1);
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

    let viewport = window.viewport_size();
    let body = match &self.transition {
      Some(trans) => self.render_transition(
        trans,
        f32::from(viewport.width),
        (f32::from(viewport.height) - TITLE_BAR_HEIGHT).max(0.0),
        palette,
        cx,
      ),
      None => self.render_screen(&self.screen, palette, ScreenFade::None, cx),
    };

    if self.transition.is_some() && !cx.reduce_motion() {
      // Watchdog only: the visuals run on GPUI's own animations.
      cx.on_next_frame(window, |this, window, cx| {
        let done = this
          .transition
          .as_ref()
          .is_none_or(|t| t.started.elapsed() >= TRANSITION_DURATION);
        if done {
          this.finish_transition(window, cx);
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

    let win_modal = !self.confirm_quit
      && self.transition.is_none()
      && matches!(&self.screen, Screen::Playing { state, .. } if state.won());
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
      .child(self.render_title_bar(palette, cx))
      .child(body);

    if let Some(flight) = &self.flight
      && let Some(to) = &flight.to
    {
      root = root.child(self.render_guess_flight(palette, flight, to));
    }

    if self.confirm_quit {
      root = root.child(self.render_quit_modal(palette, cx));
    }

    root
  }
}

fn playing_screen(level: Level) -> Screen {
  let state = GameState::new(level);
  let level_key = MODES
    .iter()
    .find(|m| std::mem::discriminant(&m.level) == std::mem::discriminant(&level))
    .map(|m| m.name)
    .unwrap_or("Custom")
    .to_string();
  Screen::Playing {
    level,
    level_key,
    state,
  }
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

fn full_anim() -> Animation {
  Animation::new(TRANSITION_DURATION).with_easing(ease_in_out)
}

// Content leaves during the first 60% of the morph, enters during the last 40%.
fn content_out_anim() -> Animation {
  Animation::new(TRANSITION_DURATION).with_easing(content_out_progress)
}

fn content_in_anim() -> Animation {
  Animation::new(TRANSITION_DURATION).with_easing(content_in_progress)
}

fn content_out_progress(d: f32) -> f32 {
  ease_in_out((d / 0.6).min(1.0))
}

fn content_in_progress(d: f32) -> f32 {
  ease_in_out(((d - 0.6) / 0.4).max(0.0))
}

fn ease_in_out(d: f32) -> f32 {
  if d < 0.5 {
    2.0 * d * d
  } else {
    let x = -2.0 * d + 2.0;
    1.0 - x * x * 0.5
  }
}

fn paint_radar_sweep(window: &mut Window, cx: f32, cy: f32, r: f32, sweep_angle: f32, color: Hsla) {
  let mut sweep = PathBuilder::fill();
  sweep.move_to(point(px(cx), px(cy)));
  let steps = 18;
  for i in 0..=steps {
    let a = sweep_angle + (i as f32 / steps as f32) * 0.65;
    sweep.line_to(point(px(cx + r * a.cos()), px(cy + r * a.sin())));
  }
  sweep.close();
  if let Ok(path) = sweep.build() {
    window.paint_path(path, color);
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

fn fanfare_canvas(palette: GuiPalette, progress: f32) -> impl IntoElement {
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
  use super::{
    SwitchWinButton, content_in_progress, content_out_progress, ease_in_out, key_bindings,
  };
  use gpui_kit::{Action, KeyBinding, KeyContext, Keymap, Keystroke, actions};

  actions!(gui_tests, [DefaultTab]);

  #[test]
  fn transition_easing_matches_sixty_forty_split() {
    assert_eq!(ease_in_out(0.0), 0.0);
    assert_eq!(ease_in_out(0.5), 0.5);
    assert_eq!(ease_in_out(1.0), 1.0);

    assert_eq!(content_out_progress(0.0), 0.0);
    assert_eq!(content_out_progress(0.6), 1.0);
    assert_eq!(content_out_progress(0.9), 1.0);

    assert_eq!(content_in_progress(0.0), 0.0);
    assert_eq!(content_in_progress(0.6), 0.0);
    assert_eq!(content_in_progress(1.0), 1.0);
  }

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

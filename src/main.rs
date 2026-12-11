use clap::Parser;
use gpui_kit::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use guess_game::game::Level;
use guess_game::{cli, gui};

#[derive(Parser)]
#[command(about = "A number-guessing game")]
struct Args {
  /// Run in CLI mode
  #[arg(short, long)]
  cli: bool,

  /// Difficulty level; skips difficulty menu
  #[arg(short, long, value_enum)]
  level: Option<LevelArg>,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum LevelArg {
  Easy,
  Medium,
  Hard,
  Extreme,
}

impl From<LevelArg> for Level {
  fn from(arg: LevelArg) -> Self {
    match arg {
      LevelArg::Easy => Level::Easy,
      LevelArg::Medium => Level::Medium,
      LevelArg::Hard => Level::Hard,
      LevelArg::Extreme => Level::Extreme,
    }
  }
}

fn main() {
  let args = Args::parse();
  let level: Option<Level> = args.level.map(Level::from);

  if args.cli {
    if let Err(error) = cli::run(level) {
      eprintln!("Application error: {error}");
      std::process::exit(1);
    }
    return;
  }

  application()
    .with_assets(gpui_kit::assets::Assets)
    .run(move |cx: &mut App| {
      gpui_kit::init(cx);
      // Quit when the window closes.
      cx.on_window_closed(|cx, _| cx.quit()).detach();
      let bounds = Bounds::centered(None, size(px(720.0), px(700.0)), cx);
      let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        show: true,
        ..gpui_kit::component::TitleBar::window_options()
      };
      gpui_kit::open_window(window_options, cx, |window, cx| {
        cx.new(|cx| gui::GuessGameApp::new(level, window, cx))
      })
      .expect("failed to open game window");
    });
}

#[cfg(target_os = "linux")]
fn application() -> gpui_kit::Application {
  use gpui_kit::{GraphicalEnvironment, WindowingModes, WindowingRequest};

  gpui_kit::platform::linux(WindowingModes::WAYLAND | WindowingModes::X11)
    .with_windowing(WindowingRequest::Windowed(GraphicalEnvironment::detect()))
}

#[cfg(not(target_os = "linux"))]
fn application() -> gpui_kit::Application {
  gpui_kit::application()
}

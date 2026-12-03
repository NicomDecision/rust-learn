use clap::{Parser, ValueEnum};
use gpui_kit::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use guess_game::{cli, gui};

#[derive(Clone, Copy, ValueEnum)]
enum Interface {
  Gui,
  Cli,
}

#[derive(Parser)]
#[command(about = "A number-guessing game")]
struct Args {
  /// Interface to run
  #[arg(long, value_enum, default_value = "gui")]
  interface: Interface,

  /// Number of unique numbers to guess (1-10); skips difficulty menu
  #[arg(short, long, value_parser = clap::value_parser!(u8).range(1..=10))]
  limit: Option<u8>,
}

fn main() {
  let args = Args::parse();

  if matches!(args.interface, Interface::Cli) {
    if let Err(error) = cli::run(args.limit) {
      eprintln!("Application error: {error}");
      std::process::exit(1);
    }
    return;
  }

  application()
    .with_assets(gpui_kit::assets::Assets)
    .run(move |cx: &mut App| {
      gpui_kit::init(cx);
      gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
      let bounds = Bounds::centered(None, size(px(720.0), px(520.0)), cx);
      let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        show: true,
        ..gpui_kit::component::TitleBar::window_options()
      };
      gpui_kit::open_window(window_options, cx, |window, cx| {
        let view = cx.new(|cx| gui::GuessGameApp::new(args.limit, window, cx));
        view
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

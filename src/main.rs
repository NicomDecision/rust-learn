use clap::{Parser, ValueEnum};
use gpui::{App, Bounds, Focusable, WindowBounds, WindowOptions, prelude::*, px, size};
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

  application().run(move |cx: &mut App| {
    let bounds = Bounds::centered(None, size(px(720.0), px(520.0)), cx);
    cx.open_window(
      WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        show: true,
        ..Default::default()
      },
      |window, cx| {
        let view = cx.new(|cx| gui::GuessGameApp::new(args.limit, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        view
      },
    )
    .expect("failed to open game window");
  });
}

#[cfg(target_os = "linux")]
fn application() -> gpui::Application {
  use gpui::{GraphicalEnvironment, WindowingModes, WindowingRequest};

  gpui_platform::linux(WindowingModes::WAYLAND | WindowingModes::X11)
    .with_windowing(WindowingRequest::Windowed(GraphicalEnvironment::detect()))
}

#[cfg(not(target_os = "linux"))]
fn application() -> gpui::Application {
  gpui_platform::application()
}

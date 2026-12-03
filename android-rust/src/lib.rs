mod android_gui;
#[path = "../../src/game.rs"]
mod game;

#[cfg(target_os = "android")]
use gpui::{App, Application, WindowOptions, prelude::*};

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
  android_logger::init_once(
    android_logger::Config::default()
      .with_max_level(log::LevelFilter::Info)
      .with_tag("guess-game"),
  );
  gpui_mobile::android::jni::install_panic_hook();
  let _platform = gpui_mobile::android::jni::init_platform(&app);
  let Some(platform) = gpui_mobile::android::jni::shared_platform() else {
    log::error!("failed to initialize GPUI Android platform");
    return;
  };

  Application::with_platform(platform.into_rc()).run(|cx: &mut App| {
    gpui_kit::init(cx);
    gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
    let result = cx.open_window(
      WindowOptions {
        window_bounds: None,
        ..Default::default()
      },
      |window, cx| {
        let content = cx.new(|_| android_gui::AndroidGuessGame::new());
        cx.new(|cx| gpui_kit::component::Root::new(content, window, cx))
      },
    );
    if let Err(error) = result {
      log::error!("failed to open Android game window: {error:#}");
      return;
    }
    cx.activate(true);
  });
}

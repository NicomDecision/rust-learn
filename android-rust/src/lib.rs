mod mobile_gui;

mod game;
mod gui_theme;

#[cfg(target_os = "android")]
use gpui::{App, Application, WindowOptions, prelude::*};

#[cfg(target_os = "ios")]
use gpui::{App, WindowOptions, prelude::*};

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
  let system_is_dark = match query_system_is_dark(&app) {
    Ok(is_dark) => is_dark,
    Err(error) => {
      log::warn!("failed to query system night mode: {error}");
      gpui_mobile::android::jni::query_night_mode_via_jni()
    }
  };

  Application::with_platform(platform.into_rc()).run(move |cx: &mut App| {
    gpui_kit::init(cx);
    let mode = if system_is_dark {
      gpui_kit::component::theme::ThemeMode::Dark
    } else {
      gpui_kit::component::theme::ThemeMode::Light
    };
    gpui_kit::component::Theme::change(mode, None, cx);
    let result = cx.open_window(
      WindowOptions {
        window_bounds: None,
        ..Default::default()
      },
      |window, cx| {
        let content = cx.new(|cx| mobile_gui::MobileGuessGame::new(window, cx));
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

#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn guess_game_ios_register_app() {
  gpui_mobile::ios::ffi::set_app_callback(Box::new(|cx: &mut App| {
    gpui_kit::init(cx);
    gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
    if let Err(error) = cx.open_window(WindowOptions::default(), |window, cx| {
      let content = cx.new(|cx| mobile_gui::MobileGuessGame::new(window, cx));
      cx.new(|cx| gpui_kit::component::Root::new(content, window, cx))
    }) {
      eprintln!("failed to open iOS game window: {error:#}");
      return;
    }
    cx.activate(true);
  }));
}

#[cfg(target_os = "android")]
fn query_system_is_dark(app: &android_activity::AndroidApp) -> Result<bool, jni::errors::Error> {
  use jni::{
    JavaVM,
    objects::{JObject, JValue},
  };

  let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
  let night_mode = vm.attach_current_thread(|env| {
    let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
    let service_name = JObject::from(env.new_string("uimode")?);
    let service = env
      .call_method(
        &activity,
        jni::jni_str!("getSystemService"),
        jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&service_name)],
      )?
      .l()?;
    if app.config().sdk_version() >= 31 {
      env.call_method(
        &service,
        jni::jni_str!("setApplicationNightMode"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(3)],
      )?;
    }
    env
      .call_method(
        &service,
        jni::jni_str!("getNightMode"),
        jni::jni_sig!("()I"),
        &[],
      )?
      .i()
  })?;

  Ok(match night_mode {
    1 => false,
    2 => true,
    _ => gpui_mobile::android::jni::query_night_mode_via_jni(),
  })
}

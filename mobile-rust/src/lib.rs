// The mobile frontend is only reachable from the Android/iOS entry points
// below. On a desktop host build those are compiled out, so every item looks
// dead. Silence that here without weakening the lint on real mobile targets.
#![cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]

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
    register_bundled_fonts(cx);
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

  // gpui-mobile's platform globals can't be re-initialised for a recreated
  // Activity, so end the process with it; the next launch cold-starts.
  log::info!("android_main: event loop exited — terminating process");
  std::process::exit(0);
}

/// Register the bundled monospace font with GPUI's text system.
///
/// The splash title's ASCII art needs a real monospace font to stay aligned.
/// Android ships `Droid Sans Mono` but iOS does not, so we embed DejaVu Sans
/// Mono and register it on both platforms for identical rendering.
#[cfg(any(target_os = "ios", target_os = "android"))]
fn register_bundled_fonts(cx: &mut App) {
  let fonts = vec![
    std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/DejaVuSansMono.ttf").as_slice()),
    std::borrow::Cow::Borrowed(
      include_bytes!("../assets/fonts/DejaVuSansMono-Bold.ttf").as_slice(),
    ),
  ];
  if let Err(error) = cx.text_system().add_fonts(fonts) {
    log::error!(target: "startup", "failed to register bundled fonts: {error:#}");
  }
}

/// Turn a panic payload into a readable message.
#[allow(dead_code)]
fn panic_payload_message(payload: &(dyn std::any::Any + Send)) -> String {
  if let Some(message) = payload.downcast_ref::<&str>() {
    (*message).to_owned()
  } else if let Some(message) = payload.downcast_ref::<String>() {
    message.clone()
  } else {
    "panic (non-string payload)".to_owned()
  }
}

/// Run `body`, turning any panic into an `Err(String)`.
///
/// iOS calls our launch callback from inside `gpui_ios_run_demo`, which is
/// `extern "C"`. A panic there can't unwind and just aborts the process, so we
/// catch it here and hand the message to Swift to show an error screen.
#[allow(dead_code)]
fn run_launch_guarded<R>(body: impl FnOnce() -> R + std::panic::UnwindSafe) -> Result<R, String> {
  std::panic::catch_unwind(body).map_err(|payload| panic_payload_message(&*payload))
}

#[cfg(target_os = "ios")]
use std::sync::{Mutex, OnceLock};

/// The latest iOS launch error, picked up by Swift through the FFI getter.
#[cfg(target_os = "ios")]
static IOS_STARTUP_ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();

#[cfg(target_os = "ios")]
fn ios_startup_error_slot() -> &'static Mutex<Option<String>> {
  IOS_STARTUP_ERROR.get_or_init(|| Mutex::new(None))
}

#[cfg(target_os = "ios")]
fn record_ios_startup_error(message: String) {
  *ios_startup_error_slot().lock().unwrap() = Some(message);
}

#[cfg(any(target_os = "ios", feature = "test-support"))]
#[derive(Clone, Copy, Default)]
struct IosPreferences {
  dark: bool,
  reduce_motion: bool,
}

#[cfg(any(target_os = "ios", feature = "test-support"))]
impl gpui::Global for IosPreferences {}

#[cfg(any(target_os = "ios", feature = "test-support"))]
impl IosPreferences {
  fn apply(self, cx: &mut gpui::App) {
    cx.set_reduce_motion(self.reduce_motion);
    cx.set_global(self);
  }
}

#[cfg(target_os = "ios")]
thread_local! {
  static IOS_PREFERENCES: std::cell::Cell<IosPreferences> = Default::default();
  static IOS_APP: std::cell::RefCell<Option<gpui::AsyncApp>> = const { std::cell::RefCell::new(None) };
}

// UIKit calls this on the main thread, outside GPUI updates, including before launch.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn guess_game_ios_set_preferences(dark: bool, reduce_motion: bool) {
  let preferences = IosPreferences {
    dark,
    reduce_motion,
  };
  IOS_PREFERENCES.set(preferences);
  let app = IOS_APP.with(|app| app.borrow().clone());
  if let Some(app) = app {
    app.update(|cx| {
      preferences.apply(cx);
    });
  }
}

#[cfg(target_os = "ios")]
fn launch_ios_app(cx: &mut App) {
  gpui_kit::init(cx);
  let preferences = IOS_PREFERENCES.get();
  preferences.apply(cx);
  let mode = if preferences.dark {
    gpui_kit::component::ThemeMode::Dark
  } else {
    gpui_kit::component::ThemeMode::Light
  };
  gpui_kit::component::Theme::change(mode, None, cx);
  register_bundled_fonts(cx);
  if let Err(error) = cx.open_window(WindowOptions::default(), |window, cx| {
    let content = cx.new(|cx| mobile_gui::MobileGuessGame::new(window, cx));
    cx.new(|cx| gpui_kit::component::Root::new(content, window, cx))
  }) {
    let message = format!("failed to open iOS game window: {error:#}");
    // stderr is /dev/null on iOS, so eprintln! would just drop this. Log it
    // and hand it to Swift instead.
    log::error!(target: "startup", "{message}");
    record_ios_startup_error(message);
    return;
  }
  IOS_APP.with(|app| *app.borrow_mut() = Some(cx.to_async()));
  cx.activate(true);
}

/// Register the GPUI iOS app callback.
///
/// The body runs inside `run_launch_guarded`, so a panic in the deep
/// open_window → wgpu/Metal path becomes an error we can show instead of
/// aborting across the extern "C" boundary.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn guess_game_ios_register_app() {
  // Give `log` an os_log sink so the wgpu/Metal errors gpui-mobile prints
  // actually show up. Only compiled for real Apple builds (`os-logging` feature).
  #[cfg(feature = "os-logging")]
  {
    let _ = oslog::OsLogger::new("com.nicomua.guessgame")
      .level_filter(log::LevelFilter::Debug)
      .category_level_filter("startup", log::LevelFilter::Trace)
      .init();
  }

  gpui_mobile::ios::ffi::set_app_callback(Box::new(|cx: &mut App| {
    let outcome = run_launch_guarded(std::panic::AssertUnwindSafe(|| {
      launch_ios_app(cx);
    }));
    if let Err(message) = outcome {
      log::error!(target: "startup", "GPUI iOS init panicked: {message}");
      record_ios_startup_error(message);
    }
  }));
}

/// Return the recorded startup error as a C string (and clear it), or null if
/// launch succeeded. Caller frees it with `guess_game_ios_free_string`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn guess_game_ios_startup_error() -> *mut std::os::raw::c_char {
  match ios_startup_error_slot().lock().unwrap().take() {
    Some(message) => match std::ffi::CString::new(message) {
      Ok(cstring) => cstring.into_raw(),
      Err(_) => std::ptr::null_mut(),
    },
    None => std::ptr::null_mut(),
  }
}

/// Free a string returned by `guess_game_ios_startup_error`.
///
/// # Safety
/// `ptr` must be null or a pointer previously returned by
/// `guess_game_ios_startup_error` and not yet freed.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guess_game_ios_free_string(ptr: *mut std::os::raw::c_char) {
  if !ptr.is_null() {
    drop(unsafe { std::ffi::CString::from_raw(ptr) });
  }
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn panic_payload_message_extracts_str_payload() {
    let payload = std::panic::catch_unwind(|| panic!("simulated renderer failure")).unwrap_err();
    assert_eq!(
      panic_payload_message(&*payload),
      "simulated renderer failure"
    );
  }

  #[test]
  fn panic_payload_message_extracts_string_payload() {
    let payload = std::panic::catch_unwind(|| panic!("{}", "simulated".to_string())).unwrap_err();
    assert_eq!(panic_payload_message(&*payload), "simulated");
  }

  /// If the launch closure panics, we get an error back instead of unwinding.
  #[test]
  fn launch_guard_returns_error_instead_of_unwinding() {
    let result = run_launch_guarded(|| -> () {
      panic!("simulated wgpu renderer failure");
    });
    assert_eq!(result, Err("simulated wgpu renderer failure".to_string()));
  }

  #[test]
  fn launch_guard_returns_value_on_success() {
    let result = run_launch_guarded(|| 42_u32);
    assert_eq!(result, Ok(42_u32));
  }
}

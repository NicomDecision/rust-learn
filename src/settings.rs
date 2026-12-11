use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
  Light,
  Dark,
}

// None = follow system.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
  #[serde(default)]
  pub language: Option<Lang>,
  #[serde(default)]
  pub theme: Option<ThemePref>,
}

impl Settings {
  pub fn load(path: &Path) -> Self {
    std::fs::read_to_string(path)
      .ok()
      .and_then(|s| serde_json::from_str(&s).ok())
      .unwrap_or_default()
  }

  pub fn save(&self, path: &Path) {
    if let Some(parent) = path.parent() {
      let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(self) {
      let _ = std::fs::write(path, json);
    }
  }
}

pub fn default_settings_path() -> Option<PathBuf> {
  if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
    return Some(PathBuf::from(xdg).join("guess-game").join("settings.json"));
  }
  std::env::var("HOME")
    .ok()
    .map(|h| PathBuf::from(h).join(".guess-game").join("settings.json"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn settings_round_trip() {
    let dir = std::env::temp_dir().join(format!("guess-game-settings-{}", std::process::id()));
    let path = dir.join("settings.json");
    let settings = Settings {
      language: Some(Lang::Uk),
      theme: Some(ThemePref::Light),
    };
    settings.save(&path);
    assert_eq!(Settings::load(&path), settings);

    let follow_system = Settings::default();
    follow_system.save(&path);
    assert_eq!(Settings::load(&path), follow_system);
    let _ = std::fs::remove_dir_all(dir);
  }
}

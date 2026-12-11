use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
  #[default]
  En,
  Uk,
}

impl Lang {
  pub fn code(self) -> &'static str {
    match self {
      Lang::En => "en",
      Lang::Uk => "uk",
    }
  }

  // "uk*" -> Ukrainian, everything else English.
  pub fn from_code(code: &str) -> Self {
    let primary = code
      .split(['-', '_'])
      .next()
      .unwrap_or("")
      .to_ascii_lowercase();
    match primary.as_str() {
      "uk" => Lang::Uk,
      _ => Lang::En,
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Lang::En => "English",
      Lang::Uk => "Українська",
    }
  }
}

pub fn system_lang() -> Lang {
  sys_locale::get_locale()
    .map(|code| Lang::from_code(&code))
    .unwrap_or(Lang::En)
}

pub fn resolve(override_lang: Option<Lang>) -> Lang {
  override_lang.unwrap_or_else(system_lang)
}

pub fn apply(override_lang: Option<Lang>) -> Lang {
  let lang = resolve(override_lang);
  rust_i18n::set_locale(lang.code());
  lang
}

#[cfg(test)]
mod tests {
  use super::*;

  fn keys_from(source: &str) -> std::collections::BTreeSet<String> {
    source
      .lines()
      .filter_map(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("_version") {
          return None;
        }
        line.split_once(':').map(|(key, _)| key.trim().to_string())
      })
      .collect()
  }

  #[test]
  fn locale_codes_resolve_with_english_fallback() {
    assert_eq!(Lang::from_code("uk"), Lang::Uk);
    assert_eq!(Lang::from_code("uk-UA"), Lang::Uk);
    assert_eq!(Lang::from_code("uk_UA"), Lang::Uk);
    assert_eq!(Lang::from_code("en-US"), Lang::En);
    assert_eq!(Lang::from_code("de"), Lang::En);
    assert_eq!(Lang::from_code(""), Lang::En);
  }

  #[test]
  fn explicit_override_wins() {
    assert_eq!(resolve(Some(Lang::En)), Lang::En);
    assert_eq!(resolve(Some(Lang::Uk)), Lang::Uk);
  }

  #[test]
  fn every_locale_has_the_same_keys() {
    let en = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/en.yml"));
    let uk = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/uk.yml"));
    let en_keys = keys_from(en);
    let uk_keys = keys_from(uk);
    assert!(!en_keys.is_empty(), "en.yml has no keys");
    assert_eq!(en_keys, uk_keys, "en.yml and uk.yml have diverged");
  }
}

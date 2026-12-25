use std::sync::LazyLock;

use aero::error::Error;
use aero::performance::Mode;
use serde::Deserialize;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

const LOCALES: &str = include_str!("locales.toml");

pub static TEXTS: LazyLock<Texts> =
    LazyLock::new(|| toml::from_str(LOCALES).expect("locales.toml is covered by a test"));

static LANGUAGE: LazyLock<Language> = LazyLock::new(|| {
    const PRIMARY_LANGUAGE: u16 = 0x3ff;
    match unsafe { GetUserDefaultUILanguage() } & PRIMARY_LANGUAGE {
        0x19 => Language::Russian,
        0x22 => Language::Ukrainian,
        _ => Language::English,
    }
});

enum Language {
    English,
    Russian,
    Ukrainian,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    en: String,
    ru: Option<String>,
    uk: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texts {
    pub silent: Text,
    pub balance: Text,
    pub performance: Text,
    pub performance_on_battery: Text,
    pub no_mode: Text,
    pub max_fans: Text,
    pub optimus: Text,
    pub eco: Text,
    pub eco_item: Text,
    pub dgpu_only: Text,
    pub dgpu_only_item: Text,
    pub switching_gpu: Text,
    pub autostart: Text,
    pub block_gigabyte: Text,
    pub exit: Text,
    pub restart_question: Text,
    unsupported_model: Text,
    firmware_unavailable: Text,
    eco_unsupported: Text,
    eco_needs_dynamic_mux: Text,
    external_display: Text,
    dgpu_busy: Text,
    dgpu_still_on: Text,
    dgpu_missing: Text,
}

impl Text {
    pub fn get(&self) -> &str {
        let translation = match *LANGUAGE {
            Language::English => None,
            Language::Russian => self.ru.as_deref(),
            Language::Ukrainian => self.uk.as_deref(),
        };
        translation.unwrap_or(&self.en)
    }

    fn with(&self, details: &str) -> String {
        self.get().replace("{details}", details)
    }
}

pub fn mode(mode: Mode) -> &'static str {
    match mode {
        Mode::Silent => TEXTS.silent.get(),
        Mode::Balance => TEXTS.balance.get(),
        Mode::Performance => TEXTS.performance.get(),
    }
}

/// System errors stay as they are, Windows words them itself.
pub fn error(error: &(dyn std::error::Error + 'static)) -> String {
    let Some(known) = error.downcast_ref::<Error>() else {
        return error.to_string();
    };
    match known {
        Error::UnsupportedModel(name) => TEXTS.unsupported_model.with(name),
        Error::FirmwareUnavailable(reason) => TEXTS.firmware_unavailable.with(reason),
        Error::EcoUnsupported => TEXTS.eco_unsupported.get().into(),
        Error::EcoNeedsDynamicMux => TEXTS.eco_needs_dynamic_mux.get().into(),
        Error::ExternalDisplay => TEXTS.external_display.get().into(),
        Error::DgpuBusy(apps) => TEXTS.dgpu_busy.with(&apps.join(", ")),
        Error::DgpuStillOn => TEXTS.dgpu_still_on.get().into(),
        Error::DgpuMissing => TEXTS.dgpu_missing.get().into(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn locales_match_the_code() {
        toml::from_str::<Texts>(LOCALES).unwrap();
    }

    #[test]
    fn translations_keep_placeholders() {
        let texts: HashMap<String, Text> = toml::from_str(LOCALES).unwrap();
        for (key, text) in texts {
            let expected = text.en.contains("{details}");
            for translation in [text.ru, text.uk].into_iter().flatten() {
                assert_eq!(translation.contains("{details}"), expected, "{key}");
            }
        }
    }
}

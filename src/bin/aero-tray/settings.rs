use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::{env, fs, io};

use aero::Result;
use aero::performance::Mode;
use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::preset::Preset;

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Settings {
    pub mode: Option<Mode>,
    pub language: Option<Language>,
    #[serde(default)]
    pub presets: Vec<Preset>,
}

fn file() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("aero-tray\\settings.toml")
}

/// A broken file is an error, otherwise the next save would erase the presets.
pub fn load() -> Result<()> {
    let settings = match fs::read_to_string(file()) {
        Ok(text) => toml::from_str(&text).map_err(|e| format!("{}\n\n{e}", file().display()))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(e.into()),
    };
    let _ = SETTINGS.set(Mutex::new(settings));
    Ok(())
}

pub fn get() -> Settings {
    shared().lock().unwrap().clone()
}

pub fn update(change: impl FnOnce(&mut Settings)) -> Result<()> {
    let mut settings = shared().lock().unwrap();
    change(&mut settings);
    let file = file();
    fs::create_dir_all(file.parent().expect("file has a parent"))?;
    fs::write(file, toml::to_string(&*settings)?)?;
    Ok(())
}

fn shared() -> &'static Mutex<Settings> {
    SETTINGS.get().expect("loaded at startup")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset::Gpu;

    #[test]
    fn presets_survive_saving() {
        let preset = |gpu| Preset {
            name: "Работа \"їєґ\"".into(),
            mode: Mode::Silent,
            gpu,
            max_fans: true,
        };
        let settings = Settings {
            mode: Some(Mode::Performance),
            language: None,
            presets: vec![preset(Some(Gpu::Eco)), preset(None)],
        };
        let text = toml::to_string(&settings).unwrap();
        let loaded: Settings = toml::from_str(&text).unwrap();
        assert_eq!(loaded.presets, settings.presets);
        assert_eq!(loaded.mode, settings.mode);
    }

    #[test]
    fn empty_file_is_valid() {
        assert!(toml::from_str::<Settings>("").unwrap().presets.is_empty());
    }
}

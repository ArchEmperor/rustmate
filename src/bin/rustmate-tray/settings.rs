use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::{env, fs, io};

use rustmate::Result;
use rustmate::performance::{Mode, Power};
use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::preset::Preset;

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Settings {
    pub mode: Option<Mode>,
    pub language: Option<Language>,
    /// Top left corner of the main window in physical pixels.
    pub window_position: Option<(i32, i32)>,
    #[serde(default)]
    pub presets_collapsed: bool,
    #[serde(default)]
    pub auto: AutoPresets,
    #[serde(default)]
    pub presets: Vec<Preset>,
}

/// Indexes of the presets to apply when the power source changes.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct AutoPresets {
    pub charger: Option<usize>,
    pub battery: Option<usize>,
}

impl Settings {
    pub fn auto_preset(&self, power: Power) -> Option<&Preset> {
        let index = match power {
            Power::Charger => self.auto.charger,
            Power::BatteryOrUsbC => self.auto.battery,
        };
        self.presets.get(index?)
    }

    pub fn remove_preset(&mut self, removed: usize) {
        self.presets.remove(removed);
        for auto in [&mut self.auto.charger, &mut self.auto.battery] {
            *auto = auto
                .filter(|&index| index != removed)
                .map(|index| index - usize::from(index > removed));
        }
    }
}

fn file() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("RustMate\\settings.toml")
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
            window_position: Some((-1200, 40)),
            presets_collapsed: true,
            auto: AutoPresets {
                charger: Some(1),
                battery: None,
            },
            presets: vec![preset(Some(Gpu::Eco)), preset(None)],
        };
        let text = toml::to_string(&settings).unwrap();
        let loaded: Settings = toml::from_str(&text).unwrap();
        assert_eq!(loaded.presets, settings.presets);
        assert_eq!(loaded.mode, settings.mode);
        assert_eq!(loaded.window_position, settings.window_position);
        assert_eq!(loaded.presets_collapsed, settings.presets_collapsed);
        assert_eq!(loaded.auto, settings.auto);
    }

    #[test]
    fn auto_presets_follow_removal() {
        let preset = |name: &str| Preset {
            name: name.into(),
            mode: Mode::Balance,
            gpu: None,
            max_fans: false,
        };
        let mut settings = Settings {
            auto: AutoPresets {
                charger: Some(2),
                battery: Some(0),
            },
            presets: ["work", "other", "game"].map(preset).into(),
            ..Default::default()
        };
        settings.remove_preset(0);
        let name = |power| settings.auto_preset(power).map(|p| p.name.as_str());
        assert_eq!(name(Power::Charger), Some("game"));
        assert_eq!(name(Power::BatteryOrUsbC), None);
    }

    #[test]
    fn empty_file_is_valid() {
        assert!(toml::from_str::<Settings>("").unwrap().presets.is_empty());
    }
}

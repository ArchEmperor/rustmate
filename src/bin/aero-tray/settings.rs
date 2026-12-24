use std::path::PathBuf;
use std::{env, fs, io};

use aero::performance::Mode;

fn mode_file() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("aero-tray\\mode.txt")
}

pub fn load_mode() -> Option<Mode> {
    Mode::parse(fs::read_to_string(mode_file()).ok()?.trim())
}

pub fn save_mode(mode: Mode) -> io::Result<()> {
    let file = mode_file();
    fs::create_dir_all(file.parent().expect("file has a parent"))?;
    fs::write(file, mode.name())
}

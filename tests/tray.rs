// The tray binary is elevated and cannot run its own tests.
#![allow(dead_code)]

#[path = "../src/bin/aero-tray/i18n.rs"]
mod i18n;
#[path = "../src/bin/aero-tray/preset.rs"]
mod preset;
#[path = "../src/bin/aero-tray/settings.rs"]
mod settings;

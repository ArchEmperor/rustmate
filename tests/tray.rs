// The tray binary is elevated and cannot run its own tests.
#![allow(dead_code)]

#[path = "../src/bin/rustmate-tray/i18n.rs"]
mod i18n;
#[path = "../src/bin/rustmate-tray/preset.rs"]
mod preset;
#[path = "../src/bin/rustmate-tray/settings.rs"]
mod settings;

<div align="center">

<img src="assets/logo.webp" width="420" alt="RustMate">

A lightweight, unofficial replacement for Gigabyte GiMATE, written in Rust.

![License: MIT](https://img.shields.io/badge/license-MIT-blue)
![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)

</div>

RustMate switches performance modes, fans and the GPU from a tray icon. It talks to the firmware directly through Gigabyte's ACPI-WMI interface, without running the GiMATE software stack. The UI is built with [Slint](https://slint.dev) and its software renderer, so the window does not wake the dGPU.

RustMate is not affiliated with or endorsed by Gigabyte.

## Features

- Silent, Balance and Performance modes (Performance falls back to Balance on battery or USB-C power)
- CPU power limits that follow the dGPU temperature
- Max fans
- GPU switching: Optimus, Eco (dGPU off) and dGPU only (needs a restart)
- Presets combining mode, GPU and fans, with automatic presets for charger and battery
- Reapplies the mode after sleep and power source changes
- Optionally blocks Gigabyte software from starting, and unblocks it again
- Optional start with Windows
- English, Russian and Ukrainian UI

The tray icon is a gear: blue for Silent, green for Balance, orange for Performance, gray when no mode is selected. A hollow gear means the dGPU is off.

## Supported hardware

| Laptop | Model file |
|---|---|
| GIGABYTE AERO X16 2WH | [`models/aero-x16-2wh.toml`](models/aero-x16-2wh.toml) |

Other models are refused at startup.

**Keep GiMATE installed.** It registers the WMI classes RustMate relies on. Blocking it from running is fine, uninstalling it is not.

## Install

Download the zip from the [latest release](https://github.com/ArchEmperor/rustmate/releases/latest) and unpack it:

- `rustmate-tray.exe` - tray app and window, asks for administrator rights
- `rustmate.exe` - command line tool, run it from an administrator terminal

Run `rustmate-tray.exe`: left click the icon for the window, right click for the menu.

- Settings are stored in `%LOCALAPPDATA%\RustMate\settings.toml`.
- "Start with Windows" copies the exe to `%ProgramFiles%\RustMate` and registers a scheduled task named `RustMate`.

### Build from source

You need a recent stable Rust (1.95 or newer) with the MSVC toolchain. The binaries appear in `target\release`.

```powershell
cargo build --release
```

## Command line

```text
rustmate status                           power source, MUX, dGPU, temperature, fans
rustmate mode silent|balance|performance  apply a mode
rustmate fan max                          run the fans at maximum until the next mode change
rustmate gpu eco|optimus                  turn the dGPU off or on
```

## How it works

Modes, fan settings, CPU limits and GPU switching are calls to the `GB_WMIACPI_Get` and `GB_WMIACPI_Set` classes in `root\WMI`. The values mirror what GiMATE sends on the same laptop.

- [GiMATE internals](docs/gimate-internals.md) - what is sent to the firmware, and what has and has not been verified
- [Research](docs/research.md) - the initial survey of the interface, related projects and risks

## Adding a model

1. Add a TOML file to `models/`, using the existing one as a template. `name` must match `Win32_ComputerSystem.Model`.
2. Register the file in `MODELS` in [`src/model.rs`](src/model.rs).

Take the values from that exact laptop. The same method IDs can mean different things on different firmware.

## Warning

RustMate writes firmware settings through an undocumented WMI interface. Not every value and scenario has been verified on hardware. Use it at your own risk.

## License

[MIT](LICENSE), by [ArchEmperor](https://github.com/ArchEmperor).

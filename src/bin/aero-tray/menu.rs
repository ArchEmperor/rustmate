use aero::gpu::Mux;
use aero::performance::{Mode, Power};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result};

use crate::worker::State;

#[derive(Clone, Copy)]
pub enum Choice {
    Mode(Mode),
    MaxFan,
    Optimus,
    Eco,
    DgpuOnly,
    Autostart,
    BlockGigabyte,
    Exit,
}

struct Item {
    label: &'static str,
    choice: Choice,
    checked: bool,
    enabled: bool,
}

fn groups(state: &State, autostart: bool, gigabyte_blocked: Option<bool>) -> [Vec<Item>; 3] {
    let item = |label, choice, checked| Item {
        label,
        choice,
        checked,
        enabled: true,
    };
    let gpu = |label, choice, checked| Item {
        label,
        choice,
        checked,
        enabled: !state.busy,
    };
    let mode = |label, mode| item(label, Choice::Mode(mode), state.mode == Some(mode));
    let performance = match state.power {
        Power::Charger => "Performance",
        Power::BatteryOrUsbC => "Performance (Balance until charger)",
    };
    let dgpu_only = state.mux == Mux::Discrete;
    let mut eco = gpu("Eco (dGPU off)", Choice::Eco, !dgpu_only && !state.dgpu_on);
    eco.enabled &= !dgpu_only;
    [
        vec![
            mode("Silent", Mode::Silent),
            mode("Balance", Mode::Balance),
            mode(performance, Mode::Performance),
            item("Max fans", Choice::MaxFan, state.max_fan),
        ],
        vec![
            gpu("Optimus", Choice::Optimus, !dgpu_only && state.dgpu_on),
            eco,
            gpu("dGPU only (restart)", Choice::DgpuOnly, dgpu_only),
        ],
        vec![
            item("Start with Windows", Choice::Autostart, autostart),
            Item {
                label: "Block Gigabyte software",
                choice: Choice::BlockGigabyte,
                checked: gigabyte_blocked == Some(true),
                enabled: gigabyte_blocked.is_some(),
            },
            item("Exit", Choice::Exit, false),
        ],
    ]
}

pub fn show(
    window: HWND,
    state: &State,
    autostart: bool,
    gigabyte_blocked: Option<bool>,
) -> Result<Option<Choice>> {
    let groups = groups(state, autostart, gigabyte_blocked);
    let mut choices = Vec::new();
    unsafe {
        let menu = CreatePopupMenu()?;
        for group in &groups {
            if !choices.is_empty() {
                AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
            }
            for item in group {
                choices.push(item.choice);
                let mut flags = MF_STRING;
                if item.checked {
                    flags |= MF_CHECKED;
                }
                if !item.enabled {
                    flags |= MF_GRAYED;
                }
                AppendMenuW(menu, flags, choices.len(), &HSTRING::from(item.label))?;
            }
        }
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        // Without focus the menu would not close on an outside click.
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let picked = TrackPopupMenu(menu, flags, cursor.x, cursor.y, None, window, None).0;
        DestroyMenu(menu)?;
        Ok((picked as usize).checked_sub(1).map(|index| choices[index]))
    }
}

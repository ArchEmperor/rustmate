//! State as text, shared by the tray tooltip and the window.

use rustmate::gpu::Mux;
use rustmate::performance::Power;

use crate::i18n::{self, TEXTS};
use crate::worker::State;

pub fn mode(state: &State) -> &'static str {
    state.mode.map_or(TEXTS.no_mode.get(), |mode| {
        i18n::mode(mode.available_on(state.power))
    })
}

pub fn gpu(state: &State) -> &'static str {
    match (state.mux, state.dgpu_on) {
        (Mux::Discrete, _) => TEXTS.dgpu_only.get(),
        (_, true) => TEXTS.optimus.get(),
        (_, false) => TEXTS.eco.get(),
    }
}

/// "Optimus → Eco" during a switch, the current state otherwise.
pub fn gpu_switch(state: &State) -> String {
    let current = gpu(state);
    match state.switching_to {
        Some(target) if target.get() != current => format!("{current} → {}", target.get()),
        _ => current.into(),
    }
}

pub fn power(state: &State) -> &'static str {
    match state.power {
        Power::Charger => TEXTS.charger.get(),
        Power::BatteryOrUsbC => TEXTS.battery.get(),
    }
}

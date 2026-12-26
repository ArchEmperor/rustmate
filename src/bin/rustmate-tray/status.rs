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
    match (state.busy, state.mux, state.dgpu_on) {
        (true, ..) => TEXTS.switching_gpu.get(),
        (_, Mux::Discrete, _) => TEXTS.dgpu_only.get(),
        (_, _, true) => TEXTS.optimus.get(),
        (_, _, false) => TEXTS.eco.get(),
    }
}

pub fn power(state: &State) -> &'static str {
    match state.power {
        Power::Charger => TEXTS.charger.get(),
        Power::BatteryOrUsbC => TEXTS.battery.get(),
    }
}

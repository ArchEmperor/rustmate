use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use rustmate::Result;
use rustmate::command::hidden;
use rustmate::firmware::Firmware;
use rustmate::gpu::{self, Mux};
use rustmate::machine::{Machine, plugged_in};
use rustmate::performance::{self, Mode, Power};
use rustmate::sensors::{self, Sensors};

use crate::i18n::{self, TEXTS, Text};
use crate::preset::{Gpu, Preset};
use crate::{gigabyte, settings};

const TEMPERATURE_POLL: Duration = Duration::from_secs(5);
/// USB-C status settles a moment after Windows reports the change.
const POWER_SETTLE: Duration = Duration::from_secs(2);

pub enum Command {
    ApplyPreset(Preset),
    SetMode(Mode),
    MaxFan,
    TurnOffDgpu,
    TurnOnDgpu,
    SetMuxAndRestart(Mux),
    BlockGigabyte(bool),
    PowerChanged,
    Resumed,
    ReadSensors,
}

#[derive(Clone)]
pub struct State {
    pub mode: Option<Mode>,
    pub power: Power,
    pub max_fan: bool,
    pub mux: Mux,
    pub dgpu_on: bool,
    /// Name of the GPU state a running switch leads to.
    pub switching_to: Option<&'static Text>,
    pub sensors: Option<Sensors>,
    pub error: Option<String>,
}

impl State {
    pub fn busy(&self) -> bool {
        self.switching_to.is_some()
    }

    pub fn matches(&self, preset: &Preset) -> bool {
        let gpu_matches = preset
            .gpu
            .is_none_or(|gpu| self.mux != Mux::Discrete && self.dgpu_on == (gpu == Gpu::Optimus));
        self.mode == Some(preset.mode) && self.max_fan == preset.max_fans && gpu_matches
    }
}

struct Worker<F> {
    machine: Machine,
    state: Arc<Mutex<State>>,
    dgpu_hot: bool,
    notify: F,
}

/// Runs until the command channel closes. `notify` fires after each state change.
pub fn run(
    commands: Receiver<Command>,
    ready: impl FnOnce(Result<Arc<Mutex<State>>>),
    notify: impl Fn(),
) {
    let (machine, state) = match connect() {
        Ok(connected) => connected,
        Err(e) => return ready(Err(e)),
    };
    let state = Arc::new(Mutex::new(state));
    ready(Ok(state.clone()));
    let mut worker = Worker {
        machine,
        state,
        dgpu_hot: false,
        notify,
    };
    worker.report(Worker::apply);

    loop {
        match commands.recv_timeout(TEMPERATURE_POLL) {
            Ok(command) => worker.report(|w| w.handle(command)),
            // A missed reading is not worth a popup, the next one is seconds away.
            Err(RecvTimeoutError::Timeout) => drop(worker.follow_temperature()),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn connect() -> Result<(Machine, State)> {
    let machine = Machine::open()?;
    let firmware = &machine.firmware;
    let state = State {
        mode: settings::get().mode,
        power: performance::power_source(firmware, plugged_in()?)?,
        max_fan: false,
        mux: gpu::mux(firmware)?,
        dgpu_on: gpu::dgpu_visible()?,
        switching_to: None,
        sensors: None,
        error: None,
    };
    Ok((machine, state))
}

impl<F: Fn()> Worker<F> {
    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap());
        (self.notify)();
    }

    fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn report(&mut self, action: impl FnOnce(&mut Self) -> Result<()>) {
        let error = action(self).err().map(|e| i18n::error(&*e));
        self.update(|state| {
            state.switching_to = None;
            state.error = error.or(state.error.take());
        });
    }

    fn handle(&mut self, command: Command) -> Result<()> {
        match command {
            Command::ApplyPreset(preset) => self.apply_preset(&preset),
            Command::SetMode(mode) => self.set_mode(mode, false),
            Command::MaxFan => {
                self.update(|state| state.max_fan = true);
                self.apply()
            }
            Command::TurnOffDgpu => self.switch_dgpu(&TEXTS.eco, gpu::turn_off_dgpu),
            Command::TurnOnDgpu => {
                self.switch_dgpu(&TEXTS.optimus, gpu::turn_on_dgpu)?;
                self.apply()
            }
            Command::SetMuxAndRestart(mux) => {
                let target = match mux {
                    Mux::Discrete => &TEXTS.dgpu_only,
                    Mux::Dynamic | Mux::MsHybrid => &TEXTS.optimus,
                };
                self.switch_dgpu(target, |firmware| gpu::set_mux(firmware, mux))?;
                // Apps may block the restart, so Eco has to be locked out right away.
                self.update(|state| state.mux = mux);
                // /t 0 lets apps with unsaved work block the restart.
                hidden("shutdown.exe").args(["/r", "/t", "0"]).spawn()?;
                Ok(())
            }
            Command::BlockGigabyte(blocked) => {
                gigabyte::set_blocked(blocked)?;
                // GiMATE may have changed the mode while it was running.
                self.apply()
            }
            Command::PowerChanged => {
                sleep(POWER_SETTLE);
                let power = performance::power_source(&self.machine.firmware, plugged_in()?)?;
                if power == self.state().power {
                    return Ok(());
                }
                self.switch_power(power)
            }
            Command::Resumed => {
                sleep(POWER_SETTLE);
                let power = performance::power_source(&self.machine.firmware, plugged_in()?)?;
                let dgpu_on = gpu::dgpu_visible()?;
                self.update(|state| state.dgpu_on = dgpu_on);
                if power == self.state().power {
                    return self.apply();
                }
                self.switch_power(power)
            }
            Command::ReadSensors => {
                // Frequent readings keep the idle timeout from firing.
                drop(self.follow_temperature());
                let sensors = sensors::read(&self.machine.firmware).ok();
                self.update(|state| state.sensors = sensors);
                Ok(())
            }
        }
    }

    fn switch_power(&mut self, power: Power) -> Result<()> {
        self.update(|state| state.power = power);
        match settings::get().auto_preset(power) {
            Some(preset) => self.apply_preset(preset),
            None => self.apply(),
        }
    }

    fn apply_preset(&mut self, preset: &Preset) -> Result<()> {
        let switched = match preset.gpu {
            Some(Gpu::Optimus) => self.switch_dgpu(&TEXTS.optimus, gpu::turn_on_dgpu),
            Some(Gpu::Eco) => self.switch_dgpu(&TEXTS.eco, gpu::turn_off_dgpu),
            None => Ok(()),
        };
        // A dGPU that refused to switch must not block the rest.
        self.set_mode(preset.mode, preset.max_fans)?;
        switched
    }

    fn set_mode(&mut self, mode: Mode, max_fan: bool) -> Result<()> {
        self.update(|state| {
            state.mode = Some(mode);
            state.max_fan = max_fan;
        });
        settings::update(|settings| settings.mode = Some(mode))?;
        self.apply()
    }

    fn switch_dgpu(
        &mut self,
        target: &'static Text,
        switch: impl FnOnce(&Firmware) -> Result<()>,
    ) -> Result<()> {
        self.update(|state| state.switching_to = Some(target));
        let result = switch(&self.machine.firmware);
        let dgpu_on = gpu::dgpu_visible()?;
        self.update(|state| state.dgpu_on = dgpu_on);
        result
    }

    fn apply(&mut self) -> Result<()> {
        let state = self.state();
        let Machine { model, firmware } = &self.machine;
        if let Some(mode) = state.mode {
            let profile = model.profile(mode, state.power);
            self.dgpu_hot = performance::dgpu_is_hot(firmware, profile)?;
            performance::apply(firmware, profile, self.dgpu_hot, state.dgpu_on)?;
        }
        if state.max_fan {
            performance::max_fan(firmware, model.max_fan_duty)?;
        }
        Ok(())
    }

    fn follow_temperature(&mut self) -> Result<()> {
        let State {
            mode: Some(mode),
            power,
            ..
        } = self.state()
        else {
            return Ok(());
        };
        let Machine { model, firmware } = &self.machine;
        let profile = model.profile(mode, power);
        let hot = performance::dgpu_is_hot(firmware, profile)?;
        if hot != self.dgpu_hot {
            performance::apply_cpu_limits(firmware, profile, hot)?;
            self.dgpu_hot = hot;
        }
        Ok(())
    }
}

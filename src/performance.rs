use wmi::WMIResult;

use crate::firmware::Firmware;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Silent,
    Balance,
    Performance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    Charger,
    BatteryOrUsbC,
}

#[derive(Debug, PartialEq)]
struct Profile {
    fan_mode: u8,
    auto_fan: u8,
    quiet: u8,
    gpu_boost: u8,
}

/// Watts.
#[derive(Debug, PartialEq)]
struct CpuLimits {
    fppt: u32,
    sppt: u32,
    spl: u32,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Silent, Self::Balance, Self::Performance];

    pub fn name(self) -> &'static str {
        match self {
            Self::Silent => "silent",
            Self::Balance => "balance",
            Self::Performance => "performance",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }

    /// GiMATE has no Performance without the charger.
    pub fn available_on(self, power: Power) -> Self {
        match (self, power) {
            (Self::Performance, Power::BatteryOrUsbC) => Self::Balance,
            _ => self,
        }
    }
}

// Values: docs/gimate-internals.md
fn profile(mode: Mode, power: Power) -> Profile {
    match mode.available_on(power) {
        Mode::Silent => Profile {
            fan_mode: 0,
            auto_fan: 0,
            quiet: 1,
            gpu_boost: 0,
        },
        Mode::Balance => Profile {
            fan_mode: 1,
            auto_fan: 0,
            quiet: 0,
            gpu_boost: (power == Power::Charger).into(),
        },
        Mode::Performance => Profile {
            fan_mode: 2,
            auto_fan: 1,
            quiet: 0,
            gpu_boost: 1,
        },
    }
}

fn cpu_limits(mode: Mode, power: Power, dgpu_hot: bool) -> CpuLimits {
    let (fppt, sppt, spl) = match (power, mode.available_on(power), dgpu_hot) {
        (Power::Charger, Mode::Silent, false) => (65, 65, 20),
        (Power::Charger, Mode::Silent, true) => (65, 45, 20),
        (Power::Charger, Mode::Performance, false) => (80, 80, 25),
        (Power::Charger, _, _) => (80, 65, 25),
        (Power::BatteryOrUsbC, Mode::Silent, _) => (30, 30, 15),
        (Power::BatteryOrUsbC, _, _) => (54, 54, 20),
    };
    CpuLimits { fppt, sppt, spl }
}

pub fn power_source(firmware: &Firmware, plugged_in: bool) -> WMIResult<Power> {
    let usb_c = firmware.get("getPdChargeInStatus")? != 0;
    Ok(if plugged_in && !usb_c {
        Power::Charger
    } else {
        Power::BatteryOrUsbC
    })
}

/// Always false off the charger: limits there do not depend on temperature.
pub fn dgpu_is_hot(firmware: &Firmware, mode: Mode, power: Power) -> WMIResult<bool> {
    if power != Power::Charger {
        return Ok(false);
    }
    let threshold = match mode {
        Mode::Silent => 66,
        Mode::Balance => 65,
        Mode::Performance => 67,
    };
    Ok(dgpu_temperature(firmware)? >= threshold)
}

/// Reads the embedded controller, so a sleeping dGPU stays asleep.
pub fn dgpu_temperature(firmware: &Firmware) -> WMIResult<u32> {
    firmware.get("getGpuTemp1")
}

pub fn apply(
    firmware: &Firmware,
    mode: Mode,
    power: Power,
    dgpu_hot: bool,
    dgpu_visible: bool,
) -> WMIResult<()> {
    let profile = profile(mode, power);
    firmware.set("SetFanModeNotify", profile.fan_mode)?;
    firmware.set("SetFixedFanStatus", 0u8)?;
    firmware.set("SetStepFanStatus", 0u8)?;
    firmware.set("SetAutoFanStatus", profile.auto_fan)?;
    firmware.set("SetNvThermalTarget", profile.quiet)?;
    if dgpu_visible {
        firmware.set("SetNvPowerConfig", profile.gpu_boost)?;
    }
    apply_cpu_limits(firmware, mode, power, dgpu_hot)
}

pub fn apply_cpu_limits(
    firmware: &Firmware,
    mode: Mode,
    power: Power,
    dgpu_hot: bool,
) -> WMIResult<()> {
    let limits = cpu_limits(mode, power, dgpu_hot);
    firmware.set("SetApuParameter1", limits.fppt * 1000)?;
    firmware.set("SetApuParameter2", limits.sppt * 1000)?;
    firmware.set("SetApuParameter3", limits.spl * 1000)?;
    firmware.set("SetSystemPowerLoad", u8::from(dgpu_hot))
}

/// Stays on until the next `apply`.
pub fn max_fan(firmware: &Firmware) -> WMIResult<()> {
    const FULL_DUTY: u8 = 100;
    firmware.set("SetFanModeNotify", 3u8)?;
    firmware.set("SetAutoFanStatus", 0u8)?;
    firmware.set("SetNvThermalTarget", 0u8)?;
    firmware.set("SetFixedFanSpeed", FULL_DUTY)?;
    firmware.set("SetGPUFanDuty", FULL_DUTY)?;
    firmware.set("SetStepFanStatus", 1u8)?;
    firmware.set("SetFixedFanStatus", 1u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn performance_falls_back_to_balance_without_charger() {
        let (power, balance) = (Power::BatteryOrUsbC, Mode::Balance);
        assert_eq!(profile(Mode::Performance, power), profile(balance, power));
        assert_eq!(
            cpu_limits(Mode::Performance, power, false),
            cpu_limits(balance, power, false)
        );
    }

    #[test]
    fn charger_limits_match_gimate() {
        let limits = |mode, hot| {
            let l = cpu_limits(mode, Power::Charger, hot);
            [l.fppt, l.sppt, l.spl]
        };
        assert_eq!(limits(Mode::Silent, false), [65, 65, 20]);
        assert_eq!(limits(Mode::Silent, true), [65, 45, 20]);
        assert_eq!(limits(Mode::Balance, false), [80, 65, 25]);
        assert_eq!(limits(Mode::Balance, true), [80, 65, 25]);
        assert_eq!(limits(Mode::Performance, false), [80, 80, 25]);
        assert_eq!(limits(Mode::Performance, true), [80, 65, 25]);
    }
}

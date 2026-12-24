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
    /// fPPT, sPPT, SPL in watts.
    cpu_limits: [u32; 3],
}

impl Mode {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "silent" => Some(Self::Silent),
            "balance" => Some(Self::Balance),
            "performance" => Some(Self::Performance),
            _ => None,
        }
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
    let charger = power == Power::Charger;
    match mode.available_on(power) {
        Mode::Silent => Profile {
            fan_mode: 0,
            auto_fan: 0,
            quiet: 1,
            gpu_boost: 0,
            cpu_limits: if charger { [65, 65, 20] } else { [30, 30, 15] },
        },
        Mode::Balance => Profile {
            fan_mode: 1,
            auto_fan: 0,
            quiet: 0,
            gpu_boost: charger.into(),
            cpu_limits: if charger { [80, 65, 25] } else { [54, 54, 20] },
        },
        Mode::Performance => Profile {
            fan_mode: 2,
            auto_fan: 1,
            quiet: 0,
            gpu_boost: 1,
            cpu_limits: [80, 80, 25],
        },
    }
}

pub fn power_source(firmware: &Firmware, plugged_in: bool) -> WMIResult<Power> {
    let usb_c = firmware.get("getPdChargeInStatus")? != 0;
    Ok(if plugged_in && !usb_c {
        Power::Charger
    } else {
        Power::BatteryOrUsbC
    })
}

pub fn apply(firmware: &Firmware, mode: Mode, power: Power, dgpu_visible: bool) -> WMIResult<()> {
    let profile = profile(mode, power);
    firmware.set("SetFanModeNotify", profile.fan_mode)?;
    firmware.set("SetFixedFanStatus", 0u8)?;
    firmware.set("SetStepFanStatus", 0u8)?;
    firmware.set("SetAutoFanStatus", profile.auto_fan)?;
    firmware.set("SetNvThermalTarget", profile.quiet)?;
    if dgpu_visible {
        firmware.set("SetNvPowerConfig", profile.gpu_boost)?;
    }
    let [fppt, sppt, spl] = profile.cpu_limits.map(|watts| watts * 1000);
    firmware.set("SetApuParameter1", fppt)?;
    firmware.set("SetApuParameter2", sppt)?;
    firmware.set("SetApuParameter3", spl)?;
    firmware.set("SetSystemPowerLoad", 0u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn performance_falls_back_to_balance_without_charger() {
        assert_eq!(
            profile(Mode::Performance, Power::BatteryOrUsbC),
            profile(Mode::Balance, Power::BatteryOrUsbC)
        );
    }

    #[test]
    fn charger_limits_match_gcc_log() {
        let limits = |mode| profile(mode, Power::Charger).cpu_limits;
        assert_eq!(limits(Mode::Silent), [65, 65, 20]);
        assert_eq!(limits(Mode::Balance), [80, 65, 25]);
        assert_eq!(limits(Mode::Performance), [80, 80, 25]);
    }
}

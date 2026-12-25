use serde::Deserialize;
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

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    fan_mode: u8,
    auto_fan: u8,
    quiet: u8,
    gpu_boost: u8,
    cpu: CpuLimits,
    hot_dgpu: Option<HotDgpu>,
}

/// CPU gives up power once the dGPU gets this warm.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct HotDgpu {
    from_celsius: u32,
    cpu: CpuLimits,
}

/// Watts.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CpuLimits {
    pub fppt: u32,
    pub sppt: u32,
    pub spl: u32,
}

impl Profile {
    pub fn cpu_limits(&self, dgpu_hot: bool) -> &CpuLimits {
        match &self.hot_dgpu {
            Some(hot) if dgpu_hot => &hot.cpu,
            _ => &self.cpu,
        }
    }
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

pub fn power_source(firmware: &Firmware, plugged_in: bool) -> WMIResult<Power> {
    let usb_c = firmware.get("getPdChargeInStatus")? != 0;
    Ok(if plugged_in && !usb_c {
        Power::Charger
    } else {
        Power::BatteryOrUsbC
    })
}

/// Always false when the profile does not depend on temperature.
pub fn dgpu_is_hot(firmware: &Firmware, profile: &Profile) -> WMIResult<bool> {
    let Some(hot) = &profile.hot_dgpu else {
        return Ok(false);
    };
    Ok(dgpu_temperature(firmware)? >= hot.from_celsius)
}

/// Reads the embedded controller, so a sleeping dGPU stays asleep.
pub fn dgpu_temperature(firmware: &Firmware) -> WMIResult<u32> {
    firmware.get("getGpuTemp1")
}

pub fn apply(
    firmware: &Firmware,
    profile: &Profile,
    dgpu_hot: bool,
    dgpu_visible: bool,
) -> WMIResult<()> {
    firmware.set("SetFanModeNotify", profile.fan_mode)?;
    firmware.set("SetFixedFanStatus", 0u8)?;
    firmware.set("SetStepFanStatus", 0u8)?;
    firmware.set("SetAutoFanStatus", profile.auto_fan)?;
    firmware.set("SetNvThermalTarget", profile.quiet)?;
    if dgpu_visible {
        firmware.set("SetNvPowerConfig", profile.gpu_boost)?;
    }
    apply_cpu_limits(firmware, profile, dgpu_hot)
}

pub fn apply_cpu_limits(firmware: &Firmware, profile: &Profile, dgpu_hot: bool) -> WMIResult<()> {
    let limits = profile.cpu_limits(dgpu_hot);
    firmware.set("SetApuParameter1", limits.fppt * 1000)?;
    firmware.set("SetApuParameter2", limits.sppt * 1000)?;
    firmware.set("SetApuParameter3", limits.spl * 1000)?;
    firmware.set("SetSystemPowerLoad", u8::from(dgpu_hot))
}

/// Stays on until the next `apply`.
pub fn max_fan(firmware: &Firmware, duty: u8) -> WMIResult<()> {
    firmware.set("SetFanModeNotify", 3u8)?;
    firmware.set("SetAutoFanStatus", 0u8)?;
    firmware.set("SetNvThermalTarget", 0u8)?;
    firmware.set("SetFixedFanSpeed", duty)?;
    firmware.set("SetGPUFanDuty", duty)?;
    firmware.set("SetStepFanStatus", 1u8)?;
    firmware.set("SetFixedFanStatus", 1u8)
}

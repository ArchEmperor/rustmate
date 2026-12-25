use wmi::WMIResult;

use crate::firmware::Firmware;

#[derive(Clone, Copy)]
pub struct Sensors {
    pub dgpu_celsius: u32,
    pub fan_rpm: [u32; 2],
}

pub fn read(firmware: &Firmware) -> WMIResult<Sensors> {
    Ok(Sensors {
        dgpu_celsius: dgpu_temperature(firmware)?,
        fan_rpm: [firmware.get("getRpm1")?, firmware.get("getRpm2")?],
    })
}

/// Reads the embedded controller, so a sleeping dGPU stays asleep.
pub fn dgpu_temperature(firmware: &Firmware) -> WMIResult<u32> {
    firmware.get("getGpuTemp1")
}

use serde::Deserialize;
use wmi::{WMIConnection, WMIResult};

use crate::Result;
use crate::firmware::Firmware;

const SUPPORTED_MODEL: &str = "GIGABYTE AERO X16 2WH";

#[derive(Deserialize)]
#[serde(rename = "Win32_ComputerSystem", rename_all = "PascalCase")]
struct ComputerSystem {
    model: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryStatus {
    power_online: bool,
}

pub fn open_firmware() -> Result<Firmware> {
    let model = WMIConnection::new()?.get::<ComputerSystem>()?.model;
    if model != SUPPORTED_MODEL {
        return Err(format!("unsupported model: {model}").into());
    }
    Firmware::open().map_err(|e| format!("firmware unavailable, run as administrator: {e}").into())
}

pub fn plugged_in() -> WMIResult<bool> {
    let wmi = WMIConnection::with_namespace_path("root\\WMI")?;
    Ok(wmi.get::<BatteryStatus>()?.power_online)
}

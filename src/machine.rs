use serde::Deserialize;
use wmi::{WMIConnection, WMIResult};

use crate::Result;
use crate::firmware::Firmware;
use crate::model::Model;

pub struct Machine {
    pub model: Model,
    pub firmware: Firmware,
}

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

impl Machine {
    pub fn open() -> Result<Self> {
        let name = WMIConnection::new()?.get::<ComputerSystem>()?.model;
        let model = Model::find(&name)?;
        let firmware = Firmware::open()
            .map_err(|e| format!("firmware unavailable, run as administrator: {e}"))?;
        Ok(Self { model, firmware })
    }
}

pub fn plugged_in() -> WMIResult<bool> {
    let wmi = WMIConnection::with_namespace_path("root\\WMI")?;
    Ok(wmi.get::<BatteryStatus>()?.power_online)
}

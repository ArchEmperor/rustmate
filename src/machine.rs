use serde::Deserialize;
use wmi::{WMIConnection, WMIResult};

pub const SUPPORTED_MODEL: &str = "GIGABYTE AERO X16 2WH";

#[derive(Deserialize)]
#[serde(rename = "Win32_ComputerSystem", rename_all = "PascalCase")]
struct ComputerSystem {
    model: String,
}

#[derive(Deserialize)]
#[serde(rename = "Win32_VideoController")]
struct VideoController {
    #[serde(rename = "PNPDeviceID")]
    pnp_device_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryStatus {
    power_online: bool,
}

pub fn model() -> WMIResult<String> {
    Ok(WMIConnection::new()?.get::<ComputerSystem>()?.model)
}

pub fn dgpu_visible() -> WMIResult<bool> {
    let adapters: Vec<VideoController> = WMIConnection::new()?.query()?;
    Ok(adapters
        .iter()
        .any(|a| a.pnp_device_id.contains("VEN_10DE")))
}

pub fn plugged_in() -> WMIResult<bool> {
    let wmi = WMIConnection::with_namespace_path("root\\WMI")?;
    Ok(wmi.get::<BatteryStatus>()?.power_online)
}

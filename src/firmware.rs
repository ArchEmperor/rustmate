use serde::Deserialize;
use wmi::{Variant, WMIConnection, WMIError, WMIResult};

const GET: &str = "GB_WMIACPI_Get";
const SET: &str = "GB_WMIACPI_Set";

#[derive(Deserialize)]
struct Instance {
    #[serde(rename = "__Path")]
    path: String,
}

#[derive(Deserialize)]
struct Output {
    #[serde(rename = "Data")]
    data: u32,
}

/// Gigabyte ACPI-WMI interface. Needs administrator rights.
pub struct Firmware {
    wmi: WMIConnection,
    get: String,
    set: String,
}

impl Firmware {
    pub fn open() -> WMIResult<Self> {
        let wmi = WMIConnection::with_namespace_path("root\\WMI")?;
        let get = instance_path(&wmi, GET)?;
        let set = instance_path(&wmi, SET)?;
        Ok(Self { wmi, get, set })
    }

    pub fn get(&self, method: &str) -> WMIResult<u32> {
        let output: Output = self
            .wmi
            .exec_method(&self.get, method, None)?
            .ok_or(WMIError::ResultEmpty)?
            .into_desr()?;
        Ok(output.data)
    }

    pub fn set(&self, method: &str, value: impl Into<Variant>) -> WMIResult<()> {
        let params = self
            .wmi
            .get_object(SET)?
            .get_method(method)?
            .ok_or(WMIError::ResultEmpty)?
            .spawn_instance()?;
        params.put_property("Data", value)?;
        self.wmi.exec_method(&self.set, method, Some(&params))?;
        Ok(())
    }
}

fn instance_path(wmi: &WMIConnection, class: &str) -> WMIResult<String> {
    let instances: Vec<Instance> = wmi.raw_query(format!("SELECT * FROM {class}"))?;
    let first = instances.into_iter().next().ok_or(WMIError::ResultEmpty)?;
    Ok(first.path)
}

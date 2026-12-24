use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::Deserialize;
use wmi::{WMIConnection, WMIResult};

use crate::Result;
use crate::command::hidden;
use crate::firmware::Firmware;

const POWER_OFF: u8 = 3;
const POWER_ON: u8 = 4;
// Delays are the ones GiMATE uses.
const DRIVER_READY: Duration = Duration::from_secs(7);
const SWITCH_COOLDOWN: Duration = Duration::from_secs(12);
const NVIDIA_SERVICES: [&str; 2] = ["NvContainerLocalSystem", "NVDisplay.ContainerLocalSystem"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mux {
    Dynamic = 0,
    Discrete = 1,
    MsHybrid = 2,
}

#[derive(Deserialize)]
#[serde(rename = "Win32_VideoController")]
struct VideoController {
    #[serde(rename = "PNPDeviceID")]
    pnp_device_id: String,
}

pub fn mux(firmware: &Firmware) -> WMIResult<Mux> {
    Ok(match firmware.get("GetPEG2orSG2")? {
        1 => Mux::Discrete,
        2 => Mux::MsHybrid,
        _ => Mux::Dynamic,
    })
}

/// Takes effect after a restart.
pub fn set_mux(firmware: &Firmware, mux: Mux) -> Result<()> {
    if mux == Mux::Discrete {
        // Restarting with the dGPU powered off could leave no display at all.
        turn_on_dgpu(firmware)?;
    }
    firmware.set("SetPEG2orSG2", mux as u8)?;
    Ok(())
}

pub fn dgpu_visible() -> WMIResult<bool> {
    let adapters: Vec<VideoController> = WMIConnection::new()?.query()?;
    Ok(adapters
        .iter()
        .any(|a| a.pnp_device_id.contains("VEN_10DE")))
}

pub fn turn_off_dgpu(firmware: &Firmware) -> Result<()> {
    if !dgpu_visible()? {
        return Ok(());
    }
    if firmware.get("getAiPowerCtlCapability")? == 0 {
        return Err("firmware cannot power off the dGPU".into());
    }
    if mux(firmware)? == Mux::Discrete {
        return Err("MUX is set to dGPU only".into());
    }
    if firmware.get("getSecondDisplay")? != 0 {
        return Err("external display is connected".into());
    }
    let busy = processes_on_dgpu()?;
    if !busy.is_empty() {
        return Err(format!(
            "close these apps first, they use the dGPU: {}",
            busy.join(", ")
        )
        .into());
    }

    let started = Instant::now();
    firmware.set("SetNvPowerConfig", POWER_OFF)?;
    sleep(Duration::from_secs(1));
    scan_devices()?;
    if dgpu_visible()? {
        firmware.set("SetNvPowerConfig", POWER_OFF)?;
        sleep(Duration::from_millis(500));
    }
    let still_visible = dgpu_visible()?;
    wait_cooldown(started);
    if still_visible {
        return Err("dGPU is still on, run `aero gpu optimus` to restore".into());
    }
    Ok(())
}

pub fn turn_on_dgpu(firmware: &Firmware) -> Result<()> {
    if dgpu_visible()? {
        return Ok(());
    }
    let started = Instant::now();
    firmware.set("SetNvPowerConfig", POWER_ON)?;
    sleep(DRIVER_READY);
    scan_devices()?;
    for service in NVIDIA_SERVICES {
        // Fails harmlessly when the service is already running.
        hidden("sc.exe").args(["start", service]).output()?;
    }
    wait_cooldown(started);
    if !dgpu_visible()? {
        return Err("dGPU did not come back, retry or reboot".into());
    }
    Ok(())
}

fn wait_cooldown(started: Instant) {
    sleep(SWITCH_COOLDOWN.saturating_sub(started.elapsed()));
}

fn scan_devices() -> Result<()> {
    let scan = hidden("pnputil.exe").arg("/scan-devices").output()?;
    if !scan.status.success() {
        return Err(format!("device scan failed: {}", scan.status).into());
    }
    Ok(())
}

fn processes_on_dgpu() -> Result<Vec<String>> {
    let monitor = hidden("nvidia-smi.exe")
        .args(["pmon", "-c", "1"])
        .output()?;
    if !monitor.status.success() {
        return Err(format!("nvidia-smi failed: {}", monitor.status).into());
    }
    Ok(parse_processes(&String::from_utf8_lossy(&monitor.stdout)))
}

/// `pmon` rows: gpu, pid, type, metrics..., command. An idle GPU has "-" as pid.
fn parse_processes(pmon: &str) -> Vec<String> {
    pmon.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let columns: Vec<&str> = line.split_whitespace().collect();
            let pid: u32 = columns.get(1)?.parse().ok()?;
            Some((pid, *columns.last()?))
        })
        .filter(|(_, name)| !matches!(*name, "dwm.exe" | "explorer.exe"))
        .map(|(pid, name)| format!("{name} ({pid})"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_apps_that_block_power_off() {
        let pmon = "# gpu   pid  type  sm  mem  command\n\
                    # Idx     #   C/G   %    %  name\n\
                    \x20   0  1234  C+G   -    -  game.exe\n\
                    \x20   0  4321    G   -    -  dwm.exe\n\
                    \x20   0     -    -   -    -  -\n";
        assert_eq!(parse_processes(pmon), ["game.exe (1234)"]);
    }
}

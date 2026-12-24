mod firmware;
mod gpu;
mod machine;
mod performance;

use std::error::Error;

use firmware::Firmware;
use performance::Mode;

const USAGE: &str =
    "usage: aero status | aero mode silent|balance|performance | aero gpu eco|optimus";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["status"] => status(),
        ["mode", name] => set_mode(Mode::parse(name).ok_or(USAGE)?),
        ["gpu", "eco"] => gpu::turn_off_dgpu(&open_firmware()?),
        ["gpu", "optimus"] => gpu::turn_on_dgpu(&open_firmware()?),
        _ => Err(USAGE.into()),
    }
}

fn open_firmware() -> Result<Firmware, Box<dyn Error>> {
    let model = machine::model()?;
    if model != machine::SUPPORTED_MODEL {
        return Err(format!("unsupported model: {model}").into());
    }
    Firmware::open().map_err(|e| format!("firmware unavailable, run as administrator: {e}").into())
}

fn status() -> Result<(), Box<dyn Error>> {
    let firmware = open_firmware()?;
    println!(
        "power: {:?}",
        performance::power_source(&firmware, machine::plugged_in()?)?
    );
    println!("mux:   {:?}", gpu::mux(&firmware)?);
    println!("dgpu:  {}", if gpu::dgpu_visible()? { "on" } else { "off" });
    println!("auto fan: {}", firmware.get("GetAutoFanStatus")?);
    Ok(())
}

fn set_mode(mode: Mode) -> Result<(), Box<dyn Error>> {
    let firmware = open_firmware()?;
    let power = performance::power_source(&firmware, machine::plugged_in()?)?;
    performance::apply(&firmware, mode, power, gpu::dgpu_visible()?)?;
    println!("applied {:?} on {power:?}", mode.available_on(power));
    Ok(())
}

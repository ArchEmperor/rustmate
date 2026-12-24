use aero::machine::{open_firmware, plugged_in};
use aero::performance::{self, Mode};
use aero::{Result, gpu};

const USAGE: &str = "usage: aero status | aero mode silent|balance|performance | aero fan max | aero gpu eco|optimus";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["status"] => status(),
        ["mode", name] => set_mode(Mode::parse(name).ok_or(USAGE)?),
        ["fan", "max"] => Ok(performance::max_fan(&open_firmware()?)?),
        ["gpu", "eco"] => gpu::turn_off_dgpu(&open_firmware()?),
        ["gpu", "optimus"] => gpu::turn_on_dgpu(&open_firmware()?),
        _ => Err(USAGE.into()),
    }
}

fn status() -> Result<()> {
    let firmware = open_firmware()?;
    println!(
        "power: {:?}",
        performance::power_source(&firmware, plugged_in()?)?
    );
    println!("mux:   {:?}", gpu::mux(&firmware)?);
    println!("dgpu:  {}", if gpu::dgpu_visible()? { "on" } else { "off" });
    println!(
        "dgpu temperature: {}",
        performance::dgpu_temperature(&firmware)?
    );
    println!("auto fan: {}", firmware.get("GetAutoFanStatus")?);
    println!(
        "fans: {} / {} rpm",
        firmware.get("getRpm1")?,
        firmware.get("getRpm2")?
    );
    Ok(())
}

fn set_mode(mode: Mode) -> Result<()> {
    let firmware = open_firmware()?;
    let power = performance::power_source(&firmware, plugged_in()?)?;
    let hot = performance::dgpu_is_hot(&firmware, mode, power)?;
    performance::apply(&firmware, mode, power, hot, gpu::dgpu_visible()?)?;
    println!("applied {:?} on {power:?}", mode.available_on(power));
    Ok(())
}

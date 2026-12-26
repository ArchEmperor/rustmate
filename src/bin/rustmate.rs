use rustmate::machine::{Machine, plugged_in};
use rustmate::performance::{self, Mode};
use rustmate::{Result, gpu, sensors};

const USAGE: &str = "usage: rustmate status | rustmate mode silent|balance|performance | rustmate fan max | rustmate gpu eco|optimus";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["status"] => status(),
        ["mode", name] => set_mode(Mode::parse(name).ok_or(USAGE)?),
        ["fan", "max"] => max_fan(),
        ["gpu", "eco"] => gpu::turn_off_dgpu(&Machine::open()?.firmware),
        ["gpu", "optimus"] => gpu::turn_on_dgpu(&Machine::open()?.firmware),
        _ => Err(USAGE.into()),
    }
}

fn max_fan() -> Result<()> {
    let Machine { model, firmware } = Machine::open()?;
    Ok(performance::max_fan(&firmware, model.max_fan_duty)?)
}

fn status() -> Result<()> {
    let firmware = Machine::open()?.firmware;
    println!(
        "power: {:?}",
        performance::power_source(&firmware, plugged_in()?)?
    );
    println!("mux:   {:?}", gpu::mux(&firmware)?);
    println!("dgpu:  {}", if gpu::dgpu_visible()? { "on" } else { "off" });
    let sensors = sensors::read(&firmware)?;
    let [first, second] = sensors.fan_rpm;
    println!("dgpu temperature: {}", sensors.dgpu_celsius);
    println!("auto fan: {}", firmware.get("GetAutoFanStatus")?);
    println!("fans: {first} / {second} rpm");
    Ok(())
}

fn set_mode(mode: Mode) -> Result<()> {
    let Machine { model, firmware } = Machine::open()?;
    let power = performance::power_source(&firmware, plugged_in()?)?;
    let profile = model.profile(mode, power);
    let hot = performance::dgpu_is_hot(&firmware, profile)?;
    performance::apply(&firmware, profile, hot, gpu::dgpu_visible()?)?;
    println!("applied {:?} on {power:?}", mode.available_on(power));
    Ok(())
}

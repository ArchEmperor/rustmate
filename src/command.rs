use std::os::windows::process::CommandExt;
use std::process::Command;

use crate::Result;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Console tool that must not flash a window when started from the tray.
pub fn hidden(program: &str) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Runs the command and turns a failure into an error with its stderr.
pub fn run(command: &mut Command) -> Result<()> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().into());
    }
    Ok(())
}

pub fn powershell(script: &str) -> Result<()> {
    run(hidden("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]))
}

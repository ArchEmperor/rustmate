use std::path::PathBuf;
use std::{env, fs};

use aero::Result;
use aero::command::hidden;

const TASK: &str = "AeroTray";

pub fn is_enabled() -> bool {
    hidden("schtasks.exe")
        .args(["/query", "/tn", TASK])
        .output()
        .is_ok_and(|query| query.status.success())
}

/// The task starts elevated, so its exe must live where only admins can write.
pub fn enable() -> Result<()> {
    let installed = PathBuf::from(env::var_os("ProgramFiles").ok_or("no ProgramFiles")?)
        .join("AeroTray\\aero-tray.exe");
    let current = env::current_exe()?;
    if current != installed {
        fs::create_dir_all(installed.parent().ok_or("no install folder")?)?;
        fs::copy(&current, &installed)?;
    }
    // schtasks.exe cannot turn off its "stop on battery" default.
    let script = format!(
        "$ErrorActionPreference = 'Stop'; \
         $user = [Security.Principal.WindowsIdentity]::GetCurrent().Name; \
         Register-ScheduledTask -Force -TaskName '{TASK}' \
         -Action (New-ScheduledTaskAction -Execute '\"{}\"') \
         -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $user) \
         -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest) \
         -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries \
         -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0)",
        installed.display()
    );
    run(hidden("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]))
}

pub fn disable() -> Result<()> {
    run(hidden("schtasks.exe").args(["/delete", "/tn", TASK, "/f"]))
}

fn run(command: &mut std::process::Command) -> Result<()> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!(
            "autostart: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(())
}

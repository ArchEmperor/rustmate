use std::path::PathBuf;
use std::{env, fs};

use rustmate::Result;
use rustmate::command::{hidden, powershell, run};

const TASK: &str = "RustMate";

pub fn is_enabled() -> bool {
    hidden("schtasks.exe")
        .args(["/query", "/tn", TASK])
        .output()
        .is_ok_and(|query| query.status.success())
}

pub fn toggle() -> Result<()> {
    if is_enabled() { disable() } else { enable() }
}

/// The task starts elevated, so its exe must live where only admins can write.
fn enable() -> Result<()> {
    let installed = PathBuf::from(env::var_os("ProgramFiles").ok_or("no ProgramFiles")?)
        .join("RustMate\\rustmate-tray.exe");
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
    powershell(&script)
}

fn disable() -> Result<()> {
    run(hidden("schtasks.exe").args(["/delete", "/tn", TASK, "/f"]))
}

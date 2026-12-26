use rustmate::Result;
use rustmate::command::powershell;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

const SERVICE_DISABLED: u32 = 4;

/// `None` when Gigabyte software is not installed.
pub fn is_blocked() -> Option<bool> {
    let mut start = 0u32;
    let mut size = size_of::<u32>() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SYSTEM\\CurrentControlSet\\Services\\GprocSrvc"),
            w!("Start"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut start).cast()),
            Some(&mut size),
        )
    };
    (result == ERROR_SUCCESS).then_some(start == SERVICE_DISABLED)
}

/// Unblocking only restores autostart, the software returns after a restart.
pub fn set_blocked(blocked: bool) -> Result<()> {
    let script = include_str!("gigabyte.ps1");
    powershell(&format!("& {{ {script} }} -Enable ${}", !blocked))
}

# What GiMATE sends to the firmware on the AERO X16 2WH

Static analysis of GiMATE 26.618.1.0 and `GBT_NbSrv` (2026-12-25); the modes were checked against a live GCC log on a 2WH (BIOS FB0A).
All calls: `root\WMI`, `GB_WMIACPI_Set` / `GB_WMIACPI_Get`, admin required.

## Modes

Source: `ucNotebook.dll`, `PfmControl.PerformanceSetting` and `FanControl.SetFanMode`.

| Method (ID) | Silent | Balance | Performance |
|---|---|---|---|
| SetFanModeNotify (237) | 0 | 1 | 2 |
| SetFixedFanStatus (106) | 0 | 0 | 0 |
| SetStepFanStatus (103) | 0 | 0 | 0 |
| SetAutoFanStatus (113) | 0 | 0 | 1 |
| SetNvThermalTarget (87) | 1 | 0 | 0 |
| SetNvPowerConfig (81), on AC | 0 | 1 | 1 |
| SetNvPowerConfig (81), not on AC | 0 | 0 | - |

- Off AC, Performance turns into Balance.
- Max fan: 237=3, 113=0, 87=0, 107=100, 71=100, 103=1, 106=1. For the AERO it is exactly 100, not the 229 from `research.md`.
- GiMATE sends the CPU limits from a separate thread; their order relative to 237 is not guaranteed.
- After sleep, GiMATE applies the mode again.

## CPU limits

Source: `CPUOC.dll`. The `2WH` model uses the `EG62VH` table. The firmware receives mW (W * 1000):
`SetApuParameter1` (243) = fPPT, `SetApuParameter2` (242) = sPPT, `SetApuParameter3` (241) = SPL.

fPPT / sPPT / SPL, W:

| Power | Silent | Balance | Performance |
|---|---|---|---|
| AC, dGPU cold | 65/65/20 | 80/65/25 | 80/80/25 |
| AC, dGPU hot | 65/45/20 | 80/65/25 | 80/65/25 |
| Battery or USB-C (`bPower` 1 and 2) | 30/30/15 | 54/54/20 | - |

- "Hot": dGPU temperature on AC of at least 66 / 65 / 67 °C (Silent / Balance / Performance), otherwise 59 °C.
- After the mode, `SetSystemPowerLoad` (137) is sent: 1 = hot, 0 = cold.

## MUX and AI Power Gear

Source: `Gbt.GpuPowerGear.Hardware.dll`, `Gbt.GpuPowerGear.Service.dll`.

- MUX: `SetPEG2orSG2` (230), 0 = Dynamic, 1 = Discrete, 2 = MsHybrid. Read: `GetPEG2orSG2` (230).
- dGPU power: `SetNvPowerConfig` (81), 4 = on, 3 = off. The same method as 0/1 in the modes.
- Support: `getAiPowerCtlCapability` (235), 0 none, 1 present, 2 present + boot settings.
- Must not be turned off if MUX = Discrete or NVIDIA DDS is active. With HDMI connected the dGPU stays on.
- Power off: release NVML, `3`, 1 s, `pnputil /scan-devices`; if the dGPU is still visible, repeat `3`.
- Power on: `4`, 7 s, `pnputil /scan-devices`, start the NVIDIA services.
- GiMATE keeps 12 s between switches.

## Scenarios

They live in `LocalState\*_List_AC.js` and `*_List_DC.js`. They are sets of application settings, not a firmware mode.

| Scenario | System Performance |
|---|---|
| Game, Creator | Performance |
| Balance, Meeting | Balance |
| Power Saving | Silent |

The rest of the files: noise cancellation, radios, privacy, sound. GiMATE handles backlight and brightness separately; this has not been analyzed.

## Verified on a 2WH (on AC, dGPU cold)

- GCC log: `SetApuParameter1-3` in Silent / Balance / Performance matched the table exactly, both from modes and from scenarios.
- `GetAutoFanStatus` = 0 / 0 / 1, as in the table.
- The Power Saving / Balance / Game scenarios give Silent / Balance / Performance on AC.
- `GetPEG2orSG2` = 0 (Dynamic), `getAiPowerCtlCapability` = 1, `getSecondDisplay` = 0, `getPdChargeInStatus` = 0.
- `GetNvPowerConfig` does not work (`Invalid object`): dGPU power cannot be read through WMI, check for the presence of the device.
- Modes switch from `rustmate.exe` with GiMATE closed (confirmed by the laptop owner).
- ECO and returning to Optimus work from `rustmate.exe` (confirmed by the laptop owner).

## Not verified

- The values of 237, 87 and 81: they are not written to the log and are known only from the code.
- What 237 itself does to the CPU limits, and whether `SetApuParameter1-3` are needed on top of it.
- Battery, hot dGPU, writing the MUX.

## What Gigabyte starts on its own

- Services: `GprocSrvc` (restarts `GCC.exe`), `Gbt.GpuPowerGear.Service`.
- Logon tasks: `AI`, `aivisual`, `GimateServiceHelper`. `GCC.exe` was also started by Task Scheduler; its task is not visible without admin.
- `HKLM\...\WOW6432Node\...\Run`: `GCCOSD`, `GbtPgOSD`.
- The WMI classes do not depend on this: their description comes from `SysWOW64\acpimof.dll`.

## For later

- Keyboard backlight on/off: candidate `GetKeyBoardBackLight` / `SetKeyBoardBackLight` (246), values not analyzed.
- Our own MOF, to keep working after GiMATE is uninstalled.

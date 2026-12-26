# GiMATE replacement for the AERO X16 2WH - research (2026-12-25)

## Verdict: partial

- No ready-made Windows application verified on the X16 2WH (modes + MUX) was found.
- The API was found and is simple: ACPI-WMI `root\WMI`, classes `GB_WMIACPI_Get/Set`. Modes and MUX need no custom driver, only admin.
- On sibling X16 models (1WH, 1VH, 4WH) modes and/or MUX are already confirmed, so our own application is realistic.

Labels: **[2WH]** - confirmed on this model, **[X16]** - on another X16, **[other]** - on other models, **[inference]** - my own conclusion.

## Hardware and what is used

- 2WH: Ryzen AI 9 HX 370, RTX 5070 Laptop 8 GB (85 W), 16" 2560x1600 165 Hz, MUX. SKU EG62WH, family `GIGABYTE AERO` [2WH: [spec](https://www.gigabyte.com/Laptop/GIGABYTE-AERO-X16-EG61H), [dmidecode](https://github.com/tangalbert919/gigabyte-laptop-wmi/issues/22)].
- MUX through reboot only, no Advanced Optimus [X16: [Jarrod](https://jarrods.tech/list-of-gaming-laptops-with-mux-switch/), gbmux].
- From a GiMATE screenshot:
  - Scenario (Game Mode selected). Five in total: Balance, Game, Creator, Power Saving, Online Meeting ([guide](https://download.gigabyte.com/FileList/Manual/GiMATE_Quick_Start_Guide_v1.1.pdf)).
  - System Performance: Silent / Balance / Performance.
  - MUX: Discrete (dGPU) Only, on/off.
  - AI Power Gear III: Optimus and others (Auto, ECO).
- Scenarios are GiMATE's own sets of settings (mode, screen, sound, camera and so on), not a firmware mode [inference]. In our app they have to be done as our own presets.

## Projects

| Project | Models | Language, license, activity | What it does / status |
|---|---|---|---|
| [cskn95/lightmate](https://github.com/cskn95/lightmate) | Gaming A16 Pro (1 verified) | Rust, MIT, 12-20 | Windows: modes, MUX, iGPU/Optimus, battery, own MOF. The closest reference. X16 not verified |
| CannibalToast/gbmux-aero-x16 (GitHub) | **X16 1WH** | Shell, MIT+"NO CLAUDE", 12-20 | Linux: MUX and dGPU power, verified on hardware. Do not copy the code (see below) |
| [datar6/aero-x16-omarchy](https://github.com/datar6/aero-x16-omarchy) | **X16 4WH** | Shell/QML, no license, 12-11 | Linux: modes via 237/87/113, charge limit |
| [goodeesh/GigaMate](https://github.com/goodeesh/GigaMate) | **X16 1VH** | Rust, MIT, 12-17 | Linux: 0xED profiles, dGPU power off. No fan curves on 1VH |
| [ejempty/aero-keyboard-fan](https://github.com/ejempty/aero-keyboard-fan) | **X16 1VH** | Python, MIT, 10-01 | Windows: max fan, RGB; CPU limits verified by test, MUX read only |
| [tangalbert919/gigabyte-laptop-wmi](https://github.com/tangalbert919/gigabyte-laptop-wmi) | all AERO/AORUS, Gaming 2025+ | C, GPL-2, 11-2026 | Linux driver: fans, charging; no MUX or 0xED. Has bugs on X16 ([#22](https://github.com/tangalbert919/gigabyte-laptop-wmi/issues/22), [#42](https://github.com/tangalbert919/gigabyte-laptop-wmi/issues/42)) |
| [bydbi-opt/Gigabyte-Lite](https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center) | AORUS/AERO up to 2024 (AORUS 15 9KF verified) | C#, MIT, 12-21 | Windows: modes, MUX. **X16 is not in the allowlist** |
| [XSM-99/AeroFan](https://github.com/XSM-99/AeroFan) | claims X16, tested on AORUS 16X | Python, no license, 11-22 | fans only |
| [mattalter2024/VoltDeck](https://github.com/mattalter2024/VoltDeck) | claims X16 | C#, MIT, 12-12 | RGB, dGPU, telemetry. Found no firmware mode or MUX calls in the code; no hardware verification visible |
| [thiagoannes/a16-control](https://github.com/thiagoannes2008-cloud/a16-control) | A16 3WH (AMD) | C#, MIT, 12-11 | Windows: modes, MUX, dGPU; [WMI analysis](https://github.com/thiagoannes2008-cloud/a16-control/blob/HEAD/docs/wmi.md) |
| [choiyoungun/a16-command](https://github.com/choiyoungun/a16-command), [HyperStrafee](https://github.com/HyperStrafee/a16-fan-control), [justin-mecham](https://github.com/justin-mecham/FanControl.GigabyteWMI) | A16 | Rust/C#, MIT, 09-01..12-23 | modes and/or fans |
| [benedikthth/a16-linux-power](https://github.com/benedikthth/gigabyte-a16-linux-power) | A16 CWH | docs, no license, 09-24 | GCC/GiMATE + DSDT analysis (static only) |
| [CHEYSOFF/OpenAorus](https://github.com/CHEYSOFF/OpenAorus) | AORUS 17G | C#, GPL-3, 09-11 | fans, battery |
| [Twicken/aeroctl-plus](https://github.com/Twicken/aeroctl-plus), [alfc](https://github.com/s-h-a-d-o-w/alfc) | older Aero/AORUS | C#/TS | useful MOF dumps |
| [Luminous418/Gimate-MacOS](https://github.com/Luminous418/Gimate-MacOS) | A16 GA6H | Swift, MIT, 12-09 | GiMATE analysis (pipe, MUX) |

Dates without a year are 2026. Separately, there are many utilities only for the X16 keyboard RGB - out of scope.

**About gbmux:** the license forbids use by Anthropic/Claude "in the interests of Anthropic" and allows third-party users their own tools. I read the repo before I saw the clause. Below there are only facts about the interface taken from it; they mostly match lightmate. Do not take code from there.

## Interface

### Basics
- `GB_WMIACPI_Get` `{ABBC0F6F-8EA1-11d1-00A0-C90629100000}` -> ACPI `WMBC`; `GB_WMIACPI_Set` `{ABBC0F75-...}` -> `WMBD`; `GB_WMIACPI_Event` `{ABBC0F72-...}`. Input `Data`, output `Data`/`DataOut`. On the X16 this is `\_SB.PCI0.AMW0` [X16].
- Without admin: `0x80041003` [other].
- **The classes are registered by GiMATE** (`SysWOW64\acpimof.dll` + `Services\WmiAcpi\MofImagePath`). After GiMATE is uninstalled they disappear (`0x80041010`). Our own MOF is needed - examples in [lightmate](https://github.com/cskn95/lightmate/blob/HEAD/crates/hw/src/firmware.mof) and ejempty [other, X16].
- Method names and IDs: [MOF dump](https://github.com/s-h-a-d-o-w/alfc/blob/HEAD/frontend/src/data/mofSet.ts), [A16 Pro dump](https://github.com/cskn95/lightmate/blob/HEAD/kesif/wmi-sinif-dokumu.txt).

### Performance modes
`SetFanModeNotify` = 237 (0xED). GCC sequences [other: A16; [lightmate](https://github.com/cskn95/lightmate/blob/HEAD/crates/core/src/perf.rs), thiagoannes]:

| Method (ID) | Silent | Balance | Performance | Turbo (max fan) |
|---|---|---|---|---|
| SetFixedFanStatus (106) | 0 | 0 | 0 | 1 |
| SetStepFanStatus (103) | 0 | 0 | 0 | 1 |
| SetAutoFanStatus (113) | 0 | 0 | 1 | 0 |
| SetNvThermalTarget (87) | 1 | 0 | 0 | 0 |
| SetFanModeNotify (237) | 0 | 1 | 2 | 3 |

- Turbo additionally: `SetFixedFanSpeed`(107)=229, `SetGPUFanDuty`(71)=229.
- `SetNvPowerConfig`(81) 0/1 (boost): per A16 CWH - 0 in Silent, 1 in the others; lightmate sends 1 only in Performance on AC. A discrepancy.
- X16 4WH (Linux): Silent `237=0, 87=1`; Balance `237=1`; Performance `237=3, 113=1` [X16]. So Performance there is 3, while GCC on the A16 sends 2. **What GiMATE sends on the 2WH - to be checked.**

What 237 does inside the X16 1VH DSDT ([AML bytes](https://github.com/goodeesh/GigaMate/blob/HEAD/docs/superpowers/plans/2026-04-19-power-limits-discovery.md)) [X16]:

| Value | GPU cTGP / Dyn.Boost | CPU on AC SPL/sPPT/fPPT, W |
|---|---|---|
| 0 | 0 / 15 | 20/65/65 |
| 1 | 10 / 15 | 25/65/80 |
| 2 | 20 / 15 | 30/80/80 |
| 3 | 20 / 15 | 25/80/80 |

- Reading the three CPU numbers as SPL/sPPT/fPPT is [inference] (it matches the GCC table for AMD).
- So 237 alone may be enough for both CPU and GPU [inference]. Separate limits: `SetApuParameter1/2/3` (243/242/241 = fPPT/sPPT/SPL, mW, uint32), verified on a 1VH in Windows [X16].
- On Intel models the CPU PL are written by the `gdrv3.sys` driver; on AMD this is not needed [other/inference].

### Fans (if needed)
- Max: `102=0, 113=0, 107=229, 71=229, 103=1, 106=1`; reset `106=0, 103=0`. [X16 1VH: values of 100 in ejempty].
- Custom curves do not work [2WH: [comment](https://github.com/tangalbert919/gigabyte-laptop-wmi/issues/22)].

## GPU: MUX and Power Gear

| GiMATE | `SetPEG2orSG2` (230) | `SetNvPowerConfig` (81) | When |
|---|---|---|---|
| dGPU Only | 1 | do not touch | reboot |
| Optimus | 0 | 4 (on) | immediately |
| ECO (iGPU only) | 0 | 3 (off) | immediately |
| Auto | 0 | 4 on AC, 3 on battery | immediately |

Sources: [lightmate](https://github.com/cskn95/lightmate/blob/HEAD/kesif/BULGULAR.md) [other], gbmux [X16 1WH].

- `GetPEG2orSG2`: 0 Dynamic, 1 Discrete, 2 MSHybrid. On the X16 it is written to EC command 0xD0 and applied at POST [X16 1WH].
- The MUX on the X16 is a hardware one and does not switch without a reboot; there is no NVIDIA DDS [X16].
- ID 230 is readable on the X16 in Windows (returned 0, 1VH). Writing it from a custom Windows application on the X16 has not been confirmed by anyone.
- **Do not use `SetPEGorSG` (80) as a fallback** (Gigabyte Lite does): in the A16 DSDT, case 0x50 writes a fan duty, not the MUX [other, checked against the DSDT].
- Before 3/4: `getAiPowerCtlCapability`(235) (= 2 on the X16 1WH), `getSecondDisplay`(161) - do not power off with HDMI connected, do not touch when MUX=1.
- Order per lightmate [other]: off - close the processes on the dGPU, `3`, rescan devices; on - `4`, wait ~7 s, `pnputil /scan-devices`; at least 12 s between switches. thiagoannes also disables the `NVDA0820` device before `3`.

## Reverse engineering GiMATE

- The UI sends JSON over a named pipe to the GCC service; the service calls WMI ([analysis](https://github.com/Luminous418/Gimate-MacOS/blob/HEAD/research/zip-drivers.md)) [other].
- Files: `ucNotebook.dll`, `Gbt.GpuPowerGear.*`, `CPUOC.dll`, `CPUOC.Resource.*.xml` (power tables per SKU), `acpimof.dll`, drivers `YccDrvv3.dll`/`gdrv3.sys`.
- Tasks/services: `GCC`, `GprocSrvc`, `GBTService`, `Gbt.GpuPowerGear.Service`. On the A16 Pro the whole stack is 9 processes and 18.7 GB on disk ([measurement](https://github.com/cskn95/lightmate/blob/HEAD/kesif/BULGULAR.md)).
- GiMATE rewrites its own settings after sleep and power source changes - do not run it together with our application [other].
- Controlling through the pipe means keeping the heavy stack; there is no point [inference].
- WMI events (`0xCE` - the GiMATE button, `0xCC` - mode) do not exist on all models.

## Risks

- **Bricking** from these WMI calls: not a single case found (which does not mean it cannot happen). Do not touch direct EC writes or the EC firmware.
- **Black screen with the MUX**: on the X16, switching to Discrete in BIOS caused a hang on the logo on the built-in screen while the external one worked; cured by returning to MSHybrid ([Mobile01](https://www.mobile01.com/topicdetail.php?f=238&t=7216340)) [X16].
- dGPU Only + NVIDIA driver 617.42: BSOD 0x19C after sleep on a 1WH ([forum](https://www.nvidia.com/en-us/geforce/forums/user/1683604/)) [X16].
- dGPU on/off: `3` leaves a flag in the EC that survives a reboot [X16 1WH]; on an A16 with FB06 the values 2/3 may write a persistent CMOS flag ([#52](https://github.com/tangalbert919/gigabyte-laptop-wmi/issues/52)) [other]. Always have a way back through `4`.
- The application window must not be rendered on the dGPU, otherwise powering it off will kill the window [other]. For us: GDI/software.
- The same IDs mean different things on different firmware: a model and BIOS check is needed.
- **Do not run lightmate as is on the X16**: it writes Intel MSRs without checking the CPU [inference from the code].
- The GCC drivers `gdrv3.sys`/`GVCIDrv64.sys` are vulnerable before GCC 26.08.28.01 ([advisory](https://www.gigabyte.com/security/security-advisory/2454)). We do not need them, so there are no blocklist/anti-cheat problems from a driver of our own [inference].

## Next options

1. **Our own in Rust, straight to WMI (recommended).** The `windows` crate, our own MOF, tray/CLI, a scheduled task with admin rights. lightmate (MIT) is the reference.
2. Fork lightmate: faster start, but the Intel/A16 parts have to be cut out, and the interface is in Turkish (Slint).
3. Fork Gigabyte Lite (C#): add the X16, remove the fallback to ID 80. Heavier in features than needed.

Before writing any write code (all read only, on the laptop itself):
- dump the `GB_WMIACPI_Get/Set` methods and the BIOS version;
- in each GiMATE mode: `GetPEG2orSG2`, `getAiPowerCtlCapability`, `GetAutoFanStatus`, `GetNvThermalTarget`, the power limit from `nvidia-smi -q -d POWER`;
- GCC service logs and `CPUOC.Resource.*.xml` from the installation - to learn the values of modes and scenarios;
- a DSDT dump if necessary.

## Open questions

- The value of 237 for Performance on the 2WH: 2 or 3.
- Whether `SetApuParameter*` are needed on top of 237.
- What exactly each of the five scenarios changes.
- Whether modes persist after sleep/power source change/reboot without GiMATE.
- Writing the MUX through WMI from Windows on the 2WH.

## Where I looked and found nothing

- Not a single report of writing modes/MUX from a third-party Windows application on the 2WH.
- Patches on lore.kernel.org for Gigabyte laptops (web search; the mainline `gigabyte-wmi` is about motherboards).
- Reddit: nothing relevant by web search. Did not crawl GitLab directly (the original [AeroCtl](https://gitlab.com/wtwrp/aeroctl) is for older Aero).
- Aorus Master 16/18 2025: only the presence of a MUX (BIOS) at Jarrod, found no verified tools.
- The GitHub search covered only repositories, there was no code search.

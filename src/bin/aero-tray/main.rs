#![windows_subsystem = "windows"]

mod autostart;
mod gigabyte;
mod i18n;
mod icon;
mod menu;
mod settings;
mod worker;

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use aero::gpu::Mux;
use i18n::TEXTS;
use menu::Choice;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::RegisterSuspendResumeNotification;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};
use worker::{Command, State};

const WM_TRAY: u32 = WM_APP;
const WM_STATE: u32 = WM_APP + 1;

struct App {
    commands: Sender<Command>,
    state: Arc<Mutex<State>>,
    taskbar_created: u32,
}

static APP: OnceLock<App> = OnceLock::new();

fn main() {
    if let Err(e) = run() {
        message(&i18n::error(&*e), MB_ICONERROR);
    }
}

fn run() -> aero::Result<()> {
    unsafe {
        let _single_instance = CreateMutexW(None, false, w!("AeroTraySingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let window = create_window()?;
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        // Explorer is not elevated, its broadcast is filtered out by default.
        ChangeWindowMessageFilterEx(window, taskbar_created, MSGFLT_ALLOW, None)?;

        let (commands, received) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let target = window.0 as isize;
        thread::spawn(move || {
            worker::run(
                received,
                |state| drop(ready.send(state.map_err(|e| i18n::error(&*e)))),
                || {
                    let window = HWND(target as *mut _);
                    let _ = PostMessageW(Some(window), WM_STATE, WPARAM(0), LPARAM(0));
                },
            )
        });
        let state = started.recv()??;
        let _ = APP.set(App {
            commands,
            state,
            taskbar_created,
        });
        show_icon(window, NIM_ADD)?;
        RegisterSuspendResumeNotification(HANDLE(window.0), DEVICE_NOTIFY_WINDOW_HANDLE)?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
    }
    Ok(())
}

/// Hidden but top-level: message-only windows do not get power broadcasts.
unsafe fn create_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("AeroTray"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("Aero"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

extern "system" fn window_proc(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = APP.get() else {
        return unsafe { DefWindowProcW(window, msg, wparam, lparam) };
    };
    match msg {
        WM_TRAY if matches!(lparam.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP) => {
            if let Err(e) = open_menu(app, window) {
                message(&i18n::error(&*e), MB_ICONERROR);
            }
        }
        WM_STATE => drop(show_icon(window, NIM_MODIFY)),
        WM_POWERBROADCAST => match wparam.0 as u32 {
            PBT_APMPOWERSTATUSCHANGE => app.send(Command::PowerChanged),
            PBT_APMRESUMEAUTOMATIC => app.send(Command::Resumed),
            _ => {}
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ if msg == app.taskbar_created => drop(show_icon(window, NIM_ADD)),
        _ => return unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
    LRESULT(0)
}

impl App {
    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

fn open_menu(app: &App, window: HWND) -> aero::Result<()> {
    let state = app.state.lock().unwrap().clone();
    let autostart = autostart::is_enabled();
    let blocked = gigabyte::is_blocked();
    let dgpu_only = state.mux == Mux::Discrete;
    match menu::show(window, &state, autostart, blocked)? {
        Some(Choice::Mode(mode)) => app.send(Command::SetMode(mode)),
        Some(Choice::MaxFan) => app.send(match state.mode {
            Some(mode) if state.max_fan => Command::SetMode(mode),
            _ => Command::MaxFan,
        }),
        Some(Choice::Optimus) if dgpu_only => restart_with(app, Mux::Dynamic),
        Some(Choice::Optimus) => app.send(Command::TurnOnDgpu),
        Some(Choice::Eco) => app.send(Command::TurnOffDgpu),
        Some(Choice::DgpuOnly) if !dgpu_only => restart_with(app, Mux::Discrete),
        Some(Choice::Autostart) if autostart => autostart::disable()?,
        Some(Choice::Autostart) => autostart::enable()?,
        Some(Choice::BlockGigabyte) => app.send(Command::BlockGigabyte(blocked == Some(false))),
        Some(Choice::Exit) => unsafe { DestroyWindow(window)? },
        Some(Choice::DgpuOnly) | None => {}
    }
    Ok(())
}

fn restart_with(app: &App, mux: Mux) {
    if message(
        TEXTS.restart_question.get(),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) == IDYES
    {
        app.send(Command::SetMuxAndRestart(mux));
    }
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Aero"),
            style | MB_SETFOREGROUND,
        )
    }
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

fn show_icon(window: HWND, action: NOTIFY_ICON_MESSAGE) -> Result<()> {
    let Some(app) = APP.get() else { return Ok(()) };
    let (state, error) = {
        let mut state = app.state.lock().unwrap();
        let error = state.error.take();
        (state.clone(), error)
    };
    let mode = state.mode.map_or(TEXTS.no_mode.get(), |mode| {
        i18n::mode(mode.available_on(state.power))
    });
    let gpu = match (state.busy, state.mux, state.dgpu_on) {
        (true, ..) => TEXTS.switching_gpu.get(),
        (_, Mux::Discrete, _) => TEXTS.dgpu_only.get(),
        (_, _, true) => TEXTS.optimus.get(),
        (_, _, false) => TEXTS.eco.get(),
    };

    let icon = icon::create(state.mode, state.dgpu_on)?;
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = icon;
    copy_text(&mut data.szTip, &format!("Aero: {mode}, {gpu}"));
    if let Some(error) = error {
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = NIIF_WARNING;
        copy_text(&mut data.szInfoTitle, "Aero");
        copy_text(&mut data.szInfo, &error);
    }
    unsafe {
        // Fails while the taskbar is not up yet, TaskbarCreated adds the icon later.
        let _ = Shell_NotifyIconW(action, &data);
        DestroyIcon(icon)
    }
}

fn copy_text(target: &mut [u16], text: &str) {
    let room = target.len() - 1;
    for (slot, unit) in target[..room].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}

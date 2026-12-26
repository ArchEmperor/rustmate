use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rustmate::Result;
use rustmate::performance::{Mode, Power};
use slint::winit_030::{WinitWindowAccessor, winit};
use slint::{
    CloseRequestResponse, ComponentHandle, Model, ModelRc, PhysicalPosition, SharedString, Timer,
    TimerMode, VecModel,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};

use crate::i18n::{self, Language, TEXTS};
use crate::preset::{Gpu, Preset};
use crate::settings::{AutoPresets, Settings};
use crate::worker::{Command, State};
use crate::{App, about, autostart, gigabyte, report, settings, status};

slint::include_modules!();

const SENSOR_POLL: Duration = Duration::from_secs(2);
/// Order of the GPU list in the preset editor.
const GPUS: [Option<Gpu>; 3] = [None, Some(Gpu::Optimus), Some(Gpu::Eco)];

struct Opened {
    ui: MainWindow,
    _sensors: Timer,
}

thread_local! {
    static OPENED: RefCell<Option<Opened>> = const { RefCell::new(None) };
}

pub fn open(app: &'static App) -> Result<()> {
    if with_ui(show_focused).transpose()?.is_some() {
        return Ok(());
    }
    let ui = MainWindow::new()?;
    connect(&ui, app);
    translate(&ui);
    let backend = ui.global::<Backend>();
    backend.set_autostart(autostart::is_enabled());
    backend.set_presets_collapsed(settings::get().presets_collapsed);
    backend.set_languages(list(Language::ALL.map(Language::name)));
    ui.window().on_close_requested(|| {
        remember_position();
        let _ = slint::invoke_from_event_loop(|| drop(OPENED.take()));
        CloseRequestResponse::HideWindow
    });
    if let Some((x, y)) = settings::get().window_position.filter(is_on_screen) {
        ui.window().set_position(PhysicalPosition::new(x, y));
    }
    show_focused(&ui)?;

    let sensors = Timer::default();
    app.send(Command::ReadSensors);
    sensors.start(TimerMode::Repeated, SENSOR_POLL, || {
        app.send(Command::ReadSensors)
    });
    OPENED.set(Some(Opened {
        ui,
        _sensors: sensors,
    }));
    refresh(&app.state());
    Ok(())
}

/// Windows leaves a window opened from the tray behind the active one.
pub fn show_focused(ui: &(impl ComponentHandle + 'static)) -> Result<()> {
    ui.show()?;
    ui.window().set_minimized(false);
    let ui = ui.clone_strong();
    // The native window appears only after show() returns.
    slint::spawn_local(async move {
        if let Ok(window) = ui.window().winit_window().await {
            // The title bar follows Windows otherwise.
            window.set_theme(Some(winit::window::Theme::Dark));
            window.focus_window();
        }
    })?;
    Ok(())
}

pub fn remember_position() {
    // A minimized window reports a position off the screen.
    let position = with_ui(|ui| (!ui.window().is_minimized()).then(|| ui.window().position()));
    if let Some(PhysicalPosition { x, y, .. }) = position.flatten() {
        report(settings::update(|s| s.window_position = Some((x, y))));
    }
}

/// The monitor may be gone since the last time. Checks a point of the title bar.
fn is_on_screen(&(x, y): &(i32, i32)) -> bool {
    let title_bar = POINT {
        x: x + 100,
        y: y + 20,
    };
    unsafe { !MonitorFromPoint(title_bar, MONITOR_DEFAULTTONULL).is_invalid() }
}

pub fn refresh(state: &State) {
    with_ui(|ui| {
        let backend = ui.global::<Backend>();
        let settings = settings::get();
        backend.set_status(status_of(state, &settings.presets));
        let presets: Vec<_> = settings.presets.iter().map(|p| row(p, state)).collect();
        // A new model rebuilds the rows and would eat a click in progress.
        if !backend.get_presets().iter().eq(presets.iter().cloned()) {
            backend.set_presets(list(presets));
            backend.set_auto_options(auto_options(&settings));
        }
        backend.set_charger_preset(option_index(settings.auto.charger));
        backend.set_battery_preset(option_index(settings.auto.battery));
        let blocked = gigabyte::is_blocked();
        backend.set_gigabyte_installed(blocked.is_some());
        backend.set_gigabyte_blocked(blocked == Some(true));
    });
}

fn with_ui<R>(action: impl FnOnce(&MainWindow) -> R) -> Option<R> {
    let ui = OPENED.with_borrow(|opened| opened.as_ref().map(|o| o.ui.clone_strong()))?;
    Some(action(&ui))
}

fn connect(ui: &MainWindow, app: &'static App) {
    let backend = ui.global::<Backend>();
    backend.on_set_mode(|index| app.send(Command::SetMode(Mode::ALL[index as usize])));
    backend.on_apply(|index| {
        let preset = settings::get().presets.swap_remove(index as usize);
        app.send(Command::ApplyPreset(preset));
    });
    backend.on_save(|index, row| {
        let preset = preset(row);
        report(settings::update(|s| match usize::try_from(index) {
            Ok(index) => s.presets[index] = preset,
            Err(_) => s.presets.push(preset),
        }));
        refresh(&app.state());
    });
    backend.on_delete(|index| {
        report(settings::update(|s| s.remove_preset(index as usize)));
        refresh(&app.state());
    });
    backend.on_collapse_presets(|collapsed| {
        report(settings::update(|s| s.presets_collapsed = collapsed));
    });
    backend.on_set_auto(|charger, battery| {
        report(settings::update(|s| {
            s.auto = AutoPresets {
                charger: preset_index(charger),
                battery: preset_index(battery),
            }
        }));
    });
    backend.on_about(|| report(about::open()));
    backend.on_set_language(|index| {
        let language = Language::ALL[index as usize];
        i18n::set_language(language);
        report(settings::update(|s| s.language = Some(language)));
        with_ui(translate);
        app.state_changed();
    });
    backend.on_toggle_autostart(|| {
        report(autostart::toggle());
        with_ui(|ui| {
            ui.global::<Backend>()
                .set_autostart(autostart::is_enabled())
        });
    });
    backend.on_toggle_gigabyte(|| {
        app.send(Command::BlockGigabyte(
            gigabyte::is_blocked() == Some(false),
        ));
    });
}

fn translate(ui: &MainWindow) {
    let backend = ui.global::<Backend>();
    backend.set_labels(Labels {
        mode: TEXTS.mode.get().into(),
        power: TEXTS.power.get().into(),
        gpu: TEXTS.gpu.get().into(),
        temperature: TEXTS.temperature.get().into(),
        fans: TEXTS.fans.get().into(),
        presets: TEXTS.presets.get().into(),
        no_presets: TEXTS.no_presets.get().into(),
        new_preset: TEXTS.new_preset.get().into(),
        name: TEXTS.name.get().into(),
        max_fans: TEXTS.max_fans.get().into(),
        active: TEXTS.active.get().into(),
        apply: TEXTS.apply.get().into(),
        edit: TEXTS.edit.get().into(),
        delete: TEXTS.delete.get().into(),
        save: TEXTS.save.get().into(),
        cancel: TEXTS.cancel.get().into(),
        language: TEXTS.language.get().into(),
        autostart: TEXTS.autostart.get().into(),
        block_gigabyte: TEXTS.block_gigabyte.get().into(),
        auto_presets: TEXTS.auto_presets.get().into(),
        on_charger: TEXTS.on_charger.get().into(),
        on_battery: TEXTS.on_battery.get().into(),
        about: TEXTS.about.get().into(),
    });
    backend.set_modes(list(Mode::ALL.map(i18n::mode)));
    backend.set_gpus(list(GPUS.map(gpu_name)));
    backend.set_auto_options(auto_options(&settings::get()));
    backend.set_language(position(&Language::ALL, &i18n::language()));
}

fn status_of(state: &State, presets: &[Preset]) -> Status {
    let active = presets.iter().find(|p| state.matches(p));
    let running = state.mode.map(|mode| mode.available_on(state.power));
    let sensors = state.sensors;
    let celsius = sensors
        .filter(|_| state.dgpu_on)
        .map(|s| s.dgpu_celsius as i32);
    let title = if state.busy() {
        TEXTS.switching_gpu.get()
    } else {
        status::mode(state)
    };
    Status {
        mode: mode_index(running),
        selected_mode: mode_index(state.mode),
        title: title.into(),
        note: note(state, active).into(),
        active_preset: active.map_or("", |p| &p.name).into(),
        busy: state.busy(),
        gpu: status::gpu_switch(state).into(),
        dgpu_on: state.dgpu_on,
        power: status::power(state).into(),
        on_charger: state.power == Power::Charger,
        temperature: celsius.map_or("-".into(), |c| slint::format!("{c} °C")),
        celsius: celsius.unwrap_or(0),
        fans: sensors.map_or("-".into(), |s| {
            let [first, second] = s.fan_rpm;
            slint::format!("{first} / {second} {}", TEXTS.rpm.get())
        }),
    }
}

/// The line under the mode name.
fn note(state: &State, active: Option<&Preset>) -> String {
    if state.busy() {
        return status::gpu_switch(state);
    }
    let mut parts = Vec::new();
    if state.mode.is_some_and(|m| m.available_on(state.power) != m) {
        parts.push(TEXTS.performance_on_battery.get().into());
    }
    parts.extend(active.map(|p| TEXTS.active_preset.with(&p.name)));
    parts.extend(state.max_fan.then(|| TEXTS.max_fans.get().into()));
    parts.join(" · ")
}

fn row(preset: &Preset, state: &State) -> PresetRow {
    PresetRow {
        name: preset.name.as_str().into(),
        active: state.matches(preset),
        mode: position(&Mode::ALL, &preset.mode),
        gpu: position(&GPUS, &preset.gpu),
        max_fans: preset.max_fans,
    }
}

fn mode_index(mode: Option<Mode>) -> i32 {
    mode.map_or(-1, |mode| position(&Mode::ALL, &mode))
}

fn preset(row: PresetRow) -> Preset {
    Preset {
        name: row.name.into(),
        mode: Mode::ALL[row.mode as usize],
        gpu: GPUS[row.gpu as usize],
        max_fans: row.max_fans,
    }
}

/// The first option leaves everything as it is, presets follow.
fn auto_options(settings: &Settings) -> ModelRc<SharedString> {
    let names = settings.presets.iter().map(|p| p.name.as_str());
    list(std::iter::once(TEXTS.do_not_change.get()).chain(names))
}

fn option_index(preset: Option<usize>) -> i32 {
    preset.map_or(0, |index| index as i32 + 1)
}

fn preset_index(option: i32) -> Option<usize> {
    usize::try_from(option - 1).ok()
}

fn gpu_name(gpu: Option<Gpu>) -> &'static str {
    match gpu {
        None => TEXTS.do_not_change.get(),
        Some(Gpu::Optimus) => TEXTS.optimus.get(),
        Some(Gpu::Eco) => TEXTS.eco.get(),
    }
}

fn position<T: PartialEq>(items: &[T], item: &T) -> i32 {
    items.iter().position(|i| i == item).unwrap_or(0) as i32
}

fn list<T: Clone + 'static>(items: impl IntoIterator<Item = impl Into<T>>) -> ModelRc<T> {
    let items: Vec<T> = items.into_iter().map(Into::into).collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

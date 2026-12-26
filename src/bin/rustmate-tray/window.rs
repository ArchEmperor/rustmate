use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rustmate::Result;
use rustmate::performance::Mode;
use slint::winit_030::WinitWindowAccessor;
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
    ui.set_autostart(autostart::is_enabled());
    ui.set_languages(list(Language::ALL.map(Language::name)));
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
        ui.set_status(status_of(state));
        let settings = settings::get();
        let presets: Vec<_> = settings.presets.iter().map(|p| row(p, state)).collect();
        // A new model rebuilds the rows and would eat a click in progress.
        if !ui.get_presets().iter().eq(presets.iter().cloned()) {
            ui.set_presets(list(presets));
            ui.set_auto_options(auto_options(&settings));
        }
        ui.set_charger_preset(option_index(settings.auto.charger));
        ui.set_battery_preset(option_index(settings.auto.battery));
        let blocked = gigabyte::is_blocked();
        ui.set_gigabyte_installed(blocked.is_some());
        ui.set_gigabyte_blocked(blocked == Some(true));
    });
}

fn with_ui<R>(action: impl FnOnce(&MainWindow) -> R) -> Option<R> {
    let ui = OPENED.with_borrow(|opened| opened.as_ref().map(|o| o.ui.clone_strong()))?;
    Some(action(&ui))
}

fn connect(ui: &MainWindow, app: &'static App) {
    ui.on_apply(|index| {
        let preset = settings::get().presets.swap_remove(index as usize);
        app.send(Command::ApplyPreset(preset));
    });
    ui.on_save(|index, row| {
        let preset = preset(row);
        report(settings::update(|s| match usize::try_from(index) {
            Ok(index) => s.presets[index] = preset,
            Err(_) => s.presets.push(preset),
        }));
        refresh(&app.state());
    });
    ui.on_delete(|index| {
        report(settings::update(|s| s.remove_preset(index as usize)));
        refresh(&app.state());
    });
    ui.on_set_auto(|charger, battery| {
        report(settings::update(|s| {
            s.auto = AutoPresets {
                charger: preset_index(charger),
                battery: preset_index(battery),
            }
        }));
    });
    ui.on_about(|| report(about::open()));
    ui.on_set_language(|index| {
        let language = Language::ALL[index as usize];
        i18n::set_language(language);
        report(settings::update(|s| s.language = Some(language)));
        with_ui(translate);
        app.state_changed();
    });
    ui.on_toggle_autostart(|| {
        report(autostart::toggle());
        with_ui(|ui| ui.set_autostart(autostart::is_enabled()));
    });
    ui.on_toggle_gigabyte(|| {
        app.send(Command::BlockGigabyte(
            gigabyte::is_blocked() == Some(false),
        ));
    });
}

fn translate(ui: &MainWindow) {
    ui.set_labels(Labels {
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
        apply: TEXTS.apply.get().into(),
        edit: TEXTS.edit.get().into(),
        delete: TEXTS.delete.get().into(),
        save: TEXTS.save.get().into(),
        cancel: TEXTS.cancel.get().into(),
        settings: TEXTS.settings.get().into(),
        language: TEXTS.language.get().into(),
        autostart: TEXTS.autostart.get().into(),
        block_gigabyte: TEXTS.block_gigabyte.get().into(),
        auto_presets: TEXTS.auto_presets.get().into(),
        on_charger: TEXTS.on_charger.get().into(),
        on_battery: TEXTS.on_battery.get().into(),
        about: TEXTS.about.get().into(),
    });
    ui.set_modes(list(Mode::ALL.map(i18n::mode)));
    ui.set_gpus(list(GPUS.map(gpu_name)));
    ui.set_language(position(&Language::ALL, &i18n::language()));
}

fn status_of(state: &State) -> Status {
    let sensors = state.sensors;
    let temperature = sensors.filter(|_| state.dgpu_on);
    Status {
        mode: status::mode(state).into(),
        power: status::power(state).into(),
        gpu: status::gpu(state).into(),
        temperature: temperature.map_or("-".into(), |s| slint::format!("{} °C", s.dgpu_celsius)),
        fans: sensors.map_or("-".into(), |s| {
            let [first, second] = s.fan_rpm;
            slint::format!("{first} / {second} {}", TEXTS.rpm.get())
        }),
        busy: state.busy,
    }
}

fn row(preset: &Preset, state: &State) -> PresetRow {
    let mut details = vec![i18n::mode(preset.mode)];
    details.extend(preset.gpu.map(|gpu| gpu_name(Some(gpu))));
    details.extend(preset.max_fans.then(|| TEXTS.max_fans.get()));
    PresetRow {
        name: preset.name.as_str().into(),
        details: details.join(" · ").into(),
        active: state.matches(preset),
        mode: position(&Mode::ALL, &preset.mode),
        gpu: position(&GPUS, &preset.gpu),
        max_fans: preset.max_fans,
    }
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

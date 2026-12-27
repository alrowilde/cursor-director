#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod art;
mod config;
mod ui_text;
mod ui_packs;
#[cfg(windows)]
mod desktop;
mod motion;
mod net;
mod previews;
mod system;
#[cfg(windows)]
mod tray;

slint::include_modules!();

use config::Config;
use ui_packs::UiPacks;
use motion::Options;
use std::{
    cell::{Cell, RefCell},
    sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Arc, Mutex},
    time::{Duration, Instant},
};
#[derive(Debug)]
pub enum Event {
    ShowSettings,
    Toggle,
    Status(i32),
    Tray(bool),
    Quit,
}

thread_local! { static LAST_CHECK: Cell<Option<Instant>> = const { Cell::new(None) }; }
fn check_version(ui: &Settings, force: bool) {
    if !cfg!(windows) { ui.set_version_state(3); return; }
    if ui.get_version_state() == 1 { return; }
    if !force && LAST_CHECK.with(|c| c.get().is_some_and(|v| v.elapsed() < Duration::from_secs(1800))) {
        return;
    }
    LAST_CHECK.with(|c| c.set(Some(Instant::now())));
    ui.set_version_state(1);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = net::latest();
        let _ = weak.upgrade_in_event_loop(move |ui| match result {
            Ok(v) => {
                ui.set_update_available(net::is_newer(&v, net::VERSION));
                ui.set_latest_version(v.into());
                ui.set_version_state(2);
            }
            Err(_) => {
                ui.set_version_state(3);
                ui.set_update_available(false);
            }
        });
    });
}

fn feedback(ui: &Settings) {
    if ui.get_feedback_sending() || !ui.get_feedback_open() { return; }
    let message = ui.get_feedback_message().to_string();
    let email = ui.get_feedback_email().trim().to_owned();
    if message.trim().is_empty() || message.chars().count() > 4000 {
        ui.set_feedback_state(4); return;
    }
    if !net::valid_email(&email) { ui.set_feedback_state(5); return; }
    let mood = match ui.get_mood() { 1 => "bad", 2 => "good", _ => return };
    ui.set_feedback_sending(true);
    ui.set_feedback_state(1);
    let language = UiPacks::code(ui.get_language_index().max(0) as usize).to_owned();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = net::feedback(message, email, mood, language);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_feedback_sending(false);
            if result.is_ok() {
                ui.set_feedback_message("".into());
                ui.set_feedback_email("".into());
                ui.set_feedback_state(2);
            } else { ui.set_feedback_state(3); }
        });
    });
}

fn snapshot(ui: &Settings) -> Config {
    let snap = |n: f32| (n * 20.).round() / 20.;
    Config {
        options: Options {
            enabled: ui.get_effect_enabled(),
            style: ui.get_style_index().clamp(0, motion::STYLE_COUNT - 1),
            scale: snap(ui.get_scale_factor()).clamp(0.6, 1.5),
            opacity: snap(ui.get_alpha()).clamp(0.25, 1.),
            follow_speed: snap(ui.get_follow_speed()).clamp(0.5, 2.),
            reach: snap(ui.get_reach()).clamp(0., 1.),
            idle: ui.get_idle_animation(),
        },
        start_hidden: ui.get_start_hidden(),
        language: usize::try_from(ui.get_language_index()).ok().filter(|&i| i < UiPacks::LANGUAGES.len()).unwrap_or(UiPacks::DEFAULT),
    }
}

fn main() -> Result<(), slint::PlatformError> {
    #[cfg(windows)]
    let _instance = match system::single_instance() {
        Ok(Some(instance)) => instance,
        Ok(None) => return Ok(()),
        Err(e) => return Err(slint::PlatformError::Other(format!("Unable to start: {e}"))),
    };
    #[cfg(windows)]
    desktop::init_dpi();
    let saved = Config::load();
    let o = saved.options;
    // Use the same GPU renderer for every settings window, including popup menus.
    // The desktop companion itself continues to use the existing lightweight GDI path.
    if std::env::var_os("SLINT_BACKEND").is_none() {
        std::env::set_var("SLINT_BACKEND", "winit-femtovg");
    }
    let ui = Settings::new()?;
    ui.set_languages(UiPacks::languages());
    let applied_language = UiPacks::apply(&ui, saved.language);
    let language = Arc::new(AtomicUsize::new(applied_language));
    let weak = ui.as_weak();
    let tray_language = language.clone();
    ui.on_language_changed(move |index| {
        if let Some(ui) = weak.upgrade() {
            if index < 0 || index as usize >= UiPacks::LANGUAGES.len() { return; }
            let i = UiPacks::apply(&ui, index as usize);
            tray_language.store(i, Ordering::Relaxed);
            ui.window().request_redraw();
        }
    });
    ui.set_app_icon(previews::app_icon());
    ui.set_current_version(net::VERSION.into());
    ui.set_effect_enabled(o.enabled);
    ui.set_style_index(o.style);
    ui.set_scale_factor(o.scale);
    ui.set_alpha(o.opacity);
    ui.set_follow_speed(o.follow_speed);
    ui.set_reach(o.reach);
    ui.set_idle_animation(o.idle);
    ui.set_start_hidden(saved.start_hidden);
    ui.set_windows_available(cfg!(windows));
    match system::autostart_enabled() {
        Ok(v) => ui.set_autostart(v),
        Err(_) => ui.set_status_code(5),
    }
    let options = Arc::new(Mutex::new(o));
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel::<Event>();
    #[cfg(windows)]
    let worker = {
        let (opts, stop, language) = (options.clone(), stop.clone(), language.clone());
        std::thread::spawn(move || desktop::run(opts, stop, language, tx))
    };
    #[cfg(not(windows))]
    { let _ = tx.send(Event::Status(7)); }

    let weak = ui.as_weak();
    ui.on_startup_changed(move |enabled| {
        if let Some(ui) = weak.upgrade() {
            match system::set_autostart(enabled) {
                Ok(()) => {
                    ui.set_autostart(enabled);
                    ui.set_status_code(if enabled { 3 } else { 4 });
                }
                Err(_) => {
                    ui.set_autostart(system::autostart_enabled().unwrap_or(!enabled));
                    ui.set_status_code(5);
                }
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_check_version(move || {
        if let Some(ui) = weak.upgrade() { check_version(&ui, true); }
    });
    let weak = ui.as_weak();
    ui.on_send_feedback(move || {
        if let Some(ui) = weak.upgrade() { feedback(&ui); }
    });
    let weak = ui.as_weak();
    ui.on_open_project(move || {
        if !system::open_url(net::PROJECT) {
            if let Some(ui) = weak.upgrade() { ui.set_status_code(6); }
        }
    });
    let weak = ui.as_weak();
    ui.on_open_releases(move || {
        if !system::open_url("https://github.com/alrowilde/cursor-director/releases") {
            if let Some(ui) = weak.upgrade() { ui.set_status_code(6); }
        }
    });
    let weak = ui.as_weak();
    ui.on_hide_requested(move || {
        if let Some(ui) = weak.upgrade() {
            let _ = ui.hide();
        }
    });
    ui.on_quit_requested(|| { let _ = slint::quit_event_loop(); });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if !weak.upgrade().is_some_and(|u| u.get_can_hide()) {
            let _ = slint::quit_event_loop();
        }
        slint::CloseRequestResponse::HideWindow
    });

    let start_in_tray = cfg!(windows) && saved.start_hidden &&
        std::env::args_os().any(|a| a == "--startup");
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let settings = options.clone();
    let tray_available = Cell::new(None);
    let persistence = RefCell::new((saved.encode(), saved.encode(), Instant::now()));
    let hidden_pending = Cell::new(start_in_tray);
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(40), move || {
        let Some(ui) = weak.upgrade() else { return; };
        while let Ok(e) = rx.try_recv() {
            match e {
                Event::ShowSettings => {
                    hidden_pending.set(false);
                    ui.set_autostart(system::autostart_enabled().unwrap_or(ui.get_autostart()));
                    let _ = ui.show();
                    system::raise_settings();
                    ui.window().request_redraw();
                    check_version(&ui, false);
                }
                Event::Toggle => ui.set_effect_enabled(!ui.get_effect_enabled()),
                Event::Status(code) => {
                    ui.set_status_code(code);
                    if hidden_pending.get() && tray_available.get().is_none() && code == 7 {
                        hidden_pending.set(false);
                        let _ = ui.show();
                        ui.window().request_redraw();
                        check_version(&ui, false);
                    }
                }
                Event::Tray(active) => {
                    tray_available.set(Some(active));
                    ui.set_can_hide(active);
                    ui.set_status_code(if active { 1 } else { 2 });
                    if !active {
                        hidden_pending.set(false);
                        let _ = ui.show();
                        ui.window().request_redraw();
                        check_version(&ui, false);
                    }
                }
                Event::Quit => { let _ = slint::quit_event_loop(); }
            }
        }
        let current = snapshot(&ui);
        if let Ok(mut o) = settings.lock() { *o = current.options; }
        let encoded = current.encode();
        let (last_written, last_seen, changed_at) = &mut *persistence.borrow_mut();
        if encoded != *last_seen {
            *last_seen = encoded.clone();
            *changed_at = Instant::now();
        }
        if encoded != *last_written && changed_at.elapsed() >= Duration::from_millis(450) {
            match current.save() {
                Ok(()) => *last_written = encoded,
                Err(_) => {
                    *changed_at = Instant::now() + Duration::from_secs(5);
                    ui.set_status_code(9);
                }
            }
        }
    });
    if !start_in_tray {
        ui.show()?;
        ui.window().request_redraw();
        check_version(&ui, false);
    }
    let result = slint::run_event_loop_until_quit();
    let _ = snapshot(&ui).save();
    stop.store(true, Ordering::Relaxed);
    #[cfg(windows)]
    let _ = worker.join();
    result
}

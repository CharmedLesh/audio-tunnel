#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod engine;
mod link;
mod mute;
mod server;
mod settings;
mod udp;
mod window;

use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent, Wry};
use tauri_plugin_autostart::ManagerExt;

use engine::{Engine, Phone};
use settings::{Language, Settings, Theme};

/// Given by Windows at sign-in, so that the window does not pop up.
const HIDDEN: &str = "--hidden";

struct Shared {
    engine: Arc<Engine>,
    key: String,
    settings: Mutex<Settings>,
    menu: Mutex<Option<(MenuItem<Wry>, MenuItem<Wry>)>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    version: &'static str,
    computer: String,
    /// None without a network.
    ip: Option<String>,
    link: String,
    qr_size: usize,
    qr_path: String,
    port_busy: bool,
    sample_rate: Option<u32>,
    phones: Vec<Phone>,
    settings: Settings,
    autostart: bool,
}

impl Shared {
    fn snapshot(&self, app: &AppHandle) -> Snapshot {
        let ip = link::local_ip();
        let link = link::url(ip.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)), &self.key);
        let (qr_size, qr_path) = link::qr(&link);
        Snapshot {
            version: env!("CARGO_PKG_VERSION"),
            computer: link::computer_name(),
            ip: ip.map(|ip| ip.to_string()),
            link,
            qr_size,
            qr_path,
            port_busy: self.engine.port_busy(),
            sample_rate: capture::current_rate(),
            phones: self.engine.phones(),
            settings: self.settings.lock().unwrap().clone(),
            autostart: app.autolaunch().is_enabled().unwrap_or(false),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.settings.lock().unwrap();
        change(&mut settings);
        settings.save();
    }

    fn translate_menu(&self) {
        let (open, quit) = menu_text(self.settings.lock().unwrap().language);
        if let Some((open_item, quit_item)) = &*self.menu.lock().unwrap() {
            let _ = open_item.set_text(open);
            let _ = quit_item.set_text(quit);
        }
    }
}

fn menu_text(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::En => ("Open Audio Tunnel", "Quit"),
        Language::Uk => ("Відкрити Audio Tunnel", "Вийти"),
        Language::Ru => ("Открыть Audio Tunnel", "Выйти"),
    }
}

#[tauri::command]
fn snapshot(app: AppHandle, shared: State<Shared>) -> Snapshot {
    shared.snapshot(&app)
}

#[tauri::command]
fn set_language(shared: State<Shared>, language: Language) {
    shared.change(|s| s.language = language);
    shared.translate_menu();
}

#[tauri::command]
fn set_theme(shared: State<Shared>, theme: Theme) {
    shared.change(|s| s.theme = theme);
}

#[tauri::command]
fn set_play_on_pc(shared: State<Shared>, on: bool) {
    shared.engine.set_play_on_pc(on);
    shared.change(|s| s.play_on_pc = on);
}

#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let autostart = app.autolaunch();
    if on {
        autostart.enable()
    } else {
        autostart.disable()
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Keeps the open window up to date and remembers the phones.
fn watch(app: AppHandle) {
    let shared = app.state::<Shared>();
    let mut known: Vec<(String, String)> = Vec::new();
    for tick in (0..5).cycle() {
        std::thread::sleep(Duration::from_millis(100));
        let phones = shared.engine.phones();
        let connected: Vec<(String, String)> = phones
            .iter()
            .map(|p| (p.name.clone(), p.ip.clone()))
            .collect();
        let changed = connected != known;
        if changed {
            shared.change(|s| {
                for (name, ip) in known.iter().chain(&connected) {
                    s.remember(name, ip);
                }
            });
            known = connected;
        }
        if !window::is_open(&app) {
            continue;
        }
        if changed || tick == 0 {
            let _ = app.emit("snapshot", shared.snapshot(&app));
        }
        if !known.is_empty() {
            let _ = app.emit("level", shared.engine.take_level());
        }
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let device = args
        .iter()
        .position(|a| a == "--device")
        .and_then(|i| args.get(i + 1).cloned());

    let settings = Settings::load();
    let key = link::load_key();
    let (open, quit) = menu_text(settings.language);
    app.manage(Shared {
        engine: Engine::start(key, device, settings.play_on_pc),
        key: engine::hex(&key),
        settings: Mutex::new(settings),
        menu: Mutex::new(None),
    });

    let open = MenuItem::with_id(app, "open", open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    *app.state::<Shared>().menu.lock().unwrap() = Some((open, quit));
    TrayIconBuilder::new()
        .icon(tauri::include_image!("icons/tray.png"))
        .tooltip("Audio Tunnel")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::open(app),
            _ => app.exit(0),
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::toggle(tray.app_handle());
            }
        })
        .build(app)?;

    window::prepare(app.handle())?;
    if !args.iter().any(|a| a == HIDDEN) {
        window::open(app.handle());
    }
    let handle = app.handle().clone();
    std::thread::spawn(move || watch(handle));
    Ok(())
}

fn main() {
    tauri::Builder::default()
        // Must come first: a second start only opens the window of the first.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::open(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .setup(setup)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            set_language,
            set_theme,
            set_play_on_pc,
            set_autostart,
            quit,
            window::fit,
            window::hide
        ])
        .build(tauri::generate_context!())
        .expect("the app window can be created")
        .run(|_, event| {
            if let RunEvent::Exit = event {
                mute::stop();
            }
        });
}

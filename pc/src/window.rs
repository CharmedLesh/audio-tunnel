//! The small window above the clock.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow, WindowEvent};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::WM_ENDSESSION;

const WIDTH: f64 = 380.0;
/// Distance to the edges of the screen.
const MARGIN: f64 = 12.0;

/// When the window last lost the focus. Clicking the tray icon takes it away
/// first, so this tells whether the window was in front.
static LEFT: Mutex<Option<Instant>> = Mutex::new(None);

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

/// Windows ends the process right after this message, so the sound is restored here.
unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_ENDSESSION && w.0 != 0 {
        crate::mute::stop();
    }
    DefSubclassProc(hwnd, message, w, l)
}

pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = window(app) {
        unsafe {
            let _ = SetWindowSubclass(HWND(window.hwnd()?.0), Some(on_message), 1, 0);
        }
        window.on_window_event(|event| {
            if let WindowEvent::Focused(false) = event {
                *LEFT.lock().unwrap() = Some(Instant::now());
            }
        });
    }
    Ok(())
}

pub fn is_open(app: &AppHandle) -> bool {
    window(app).is_some_and(|w| w.is_visible().unwrap_or(false))
}

pub fn open(app: &AppHandle) {
    if let Some(window) = window(app) {
        let _ = place(&window, None);
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn toggle(app: &AppHandle) {
    let was_in_front = LEFT
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if is_open(app) && was_in_front {
        hide(app.clone());
    } else {
        open(app);
    }
}

#[tauri::command]
pub fn hide(app: AppHandle) {
    if let Some(window) = window(&app) {
        let _ = window.hide();
    }
}

/// Makes the window as tall as its content; longer content scrolls.
#[tauri::command]
pub fn fit(app: AppHandle, height: f64) -> tauri::Result<()> {
    window(&app).map_or(Ok(()), |w| place(&w, Some(height)))
}

/// Moves the window to the bottom right corner of the main screen.
fn place(window: &WebviewWindow, height: Option<f64>) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        return Ok(());
    };
    let (area, scale) = (monitor.work_area(), monitor.scale_factor());
    let room = f64::from(area.size.height) / scale - 2.0 * MARGIN;
    let height = match height {
        Some(height) => height.min(room),
        None => f64::from(window.inner_size()?.height) / window.scale_factor()?,
    };
    window.set_size(LogicalSize::new(WIDTH, height))?;
    let edge = |start: i32, length: u32, own: f64| {
        start + length as i32 - ((own + MARGIN) * scale).round() as i32
    };
    window.set_position(PhysicalPosition::new(
        edge(area.position.x, area.size.width, WIDTH),
        edge(area.position.y, area.size.height, height),
    ))
}

//! Silences the PC's own output while a phone is listening.
//!
//! Loopback capture takes the sound before the device's mute switch, so the
//! phone still gets it. The device being muted is noted in a file, so that the
//! next start can undo the mute if this process was killed.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::System::Com::{CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

use crate::capture::{device_by_id, device_id, find_device};

/// Rides out a short reconnect without a burst of sound from the speakers.
const GRACE: Duration = Duration::from_secs(3);

static QUIT: AtomicBool = AtomicBool::new(false);
static RESTORED: AtomicBool = AtomicBool::new(false);

struct Muted {
    id: String,
    volume: IAudioEndpointVolume,
    /// False if the user had already muted the device.
    restore: bool,
}

impl Muted {
    fn new(id: String) -> Result<Self> {
        let volume = volume_of(&id)?;
        let restore = unsafe { !volume.GetMute()?.as_bool() };
        if restore {
            if let Err(e) = std::fs::write(note(), &id) {
                eprintln!("Could not note the muted device: {e}");
            }
        }
        let muted = Muted {
            id,
            volume,
            restore,
        };
        muted.enforce()?;
        Ok(muted)
    }

    /// Volume keys unmute the device, so this is repeated.
    fn enforce(&self) -> Result<()> {
        unsafe {
            if !self.volume.GetMute()?.as_bool() {
                self.volume.SetMute(true, std::ptr::null())?;
            }
        }
        Ok(())
    }
}

impl Drop for Muted {
    fn drop(&mut self) {
        if !self.restore {
            return;
        }
        match unsafe { self.volume.SetMute(false, std::ptr::null()) } {
            Ok(()) => {
                let _ = std::fs::remove_file(note());
            }
            Err(e) => eprintln!("Could not unmute the PC: {e}"),
        }
    }
}

fn note() -> PathBuf {
    std::env::temp_dir().join("audio-tunnel-muted.txt")
}

fn volume_of(id: &str) -> Result<IAudioEndpointVolume> {
    unsafe { device_by_id(id)?.Activate(CLSCTX_ALL, None) }
}

fn undo_leftover_mute() {
    let Ok(id) = std::fs::read_to_string(note()) else {
        return;
    };
    let undone = volume_of(&id).and_then(|v| unsafe { v.SetMute(false, std::ptr::null()) });
    match undone {
        Ok(()) => {
            let _ = std::fs::remove_file(note());
        }
        Err(e) => eprintln!("Could not unmute after the last run: {e}"),
    }
}

/// Gives the sound back before the program ends.
pub fn stop() {
    QUIT.store(true, Ordering::SeqCst);
    let started = Instant::now();
    while !RESTORED.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn run(filter: Option<String>, listening: impl Fn() -> bool, allowed: impl Fn() -> bool) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    undo_leftover_mute();

    let mut muted: Option<Muted> = None;
    let mut last_listener: Option<Instant> = None;
    while !QUIT.load(Ordering::SeqCst) {
        if allowed() {
            last_listener = None;
        } else if listening() {
            last_listener = Some(Instant::now());
        }
        if last_listener.is_some_and(|t| t.elapsed() < GRACE) {
            let result = find_device(filter.as_deref())
                .and_then(|d| device_id(&d))
                .and_then(|id| match &muted {
                    Some(m) if m.id == id => m.enforce(),
                    _ => {
                        // Mute the new device before the old one is restored.
                        muted = Some(Muted::new(id)?);
                        Ok(())
                    }
                });
            if let Err(e) = result {
                eprintln!("Could not mute the PC: {e}");
                muted = None;
                std::thread::sleep(Duration::from_secs(1));
            }
        } else {
            muted = None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(muted);
    RESTORED.store(true, Ordering::SeqCst);
}

//! Runs the capture, the network and the mute in the background and reports
//! what they are doing.

use std::net::{TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;

use crate::link::PORT;
use crate::udp::{Report, UdpClients};
use crate::{capture, mute, server};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Phone {
    /// Empty if the phone did not say.
    pub name: String,
    pub ip: String,
    pub connected_seconds: u64,
    /// Listening on the web page instead of in the app.
    pub browser: bool,
    pub report: Option<Report>,
}

#[derive(Default)]
pub struct Engine {
    browsers: server::Clients,
    apps: OnceLock<UdpClients>,
    port_busy: AtomicBool,
    play_on_pc: AtomicBool,
    level: AtomicU32,
}

impl Engine {
    pub fn start(key: [u8; 8], device: Option<String>, play_on_pc: bool) -> Arc<Self> {
        let engine = Arc::new(Engine::default());
        engine.set_play_on_pc(play_on_pc);
        {
            let (engine, device) = (engine.clone(), device.clone());
            std::thread::spawn(move || {
                mute::run(
                    device,
                    || engine.listeners() > 0,
                    || engine.play_on_pc.load(Ordering::Relaxed),
                )
            });
        }
        {
            let engine = engine.clone();
            std::thread::spawn(move || engine.serve(key));
        }
        {
            let engine = engine.clone();
            std::thread::spawn(move || {
                capture::run(
                    device,
                    || engine.listeners() > 0,
                    |packet| {
                        if let Some(apps) = engine.apps.get() {
                            apps.broadcast(&packet);
                        }
                        engine.browsers.broadcast(&packet);
                        let peak = packet.samples.iter().map(|s| s.unsigned_abs()).max();
                        engine
                            .level
                            .fetch_max(peak.unwrap_or(0).into(), Ordering::Relaxed);
                    },
                )
            });
        }
        engine
    }

    /// Waits for the port if another program holds it.
    fn serve(&self, key: [u8; 8]) {
        let (listener, socket) = loop {
            let listener = TcpListener::bind(("0.0.0.0", PORT));
            let socket = UdpSocket::bind(("0.0.0.0", PORT));
            if let (Ok(listener), Ok(socket)) = (listener, socket) {
                break (listener, socket);
            }
            self.port_busy.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(2));
        };
        self.port_busy.store(false, Ordering::Relaxed);
        let browsers = self.browsers.clone();
        let text_key = hex(&key);
        std::thread::spawn(move || server::serve(listener, text_key, browsers));
        self.apps.get_or_init(|| UdpClients::new(socket)).serve(key);
    }

    fn listeners(&self) -> usize {
        self.browsers.connected() + self.apps.get().map_or(0, UdpClients::connected)
    }

    pub fn phones(&self) -> Vec<Phone> {
        let mut phones = self.apps.get().map_or_else(Vec::new, UdpClients::list);
        phones.extend(self.browsers.list());
        phones
    }

    pub fn port_busy(&self) -> bool {
        self.port_busy.load(Ordering::Relaxed)
    }

    pub fn set_play_on_pc(&self, on: bool) {
        self.play_on_pc.store(on, Ordering::Relaxed);
    }

    /// Highest sample since the last call, 0 to 1.
    pub fn take_level(&self) -> f32 {
        self.level.swap(0, Ordering::Relaxed) as f32 / 32768.0
    }
}

pub fn hex(key: &[u8]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

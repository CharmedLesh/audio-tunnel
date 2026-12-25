//! Serves the player page and streams audio to it over a WebSocket.
//!
//! Binary messages, little endian, 16-byte header:
//!   audio: u32 0, u32 sample rate, f64 capture time (ms), i16 stereo samples
//!   pong:  u32 1, u32 0, f64 server time (ms), f64 echoed client time (ms)
//! The client sends an 8-byte f64 (its own time) as a ping.

use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tungstenite::Message;

use crate::capture::{now_ms, Packet};
use crate::engine::Phone;

const PAGE: &str = include_str!("index.html");
/// Packets waiting for a slow client before new ones are dropped.
const QUEUE: usize = 16;

type Frame = Arc<Vec<u8>>;
type Connections = Arc<Mutex<Vec<(IpAddr, Instant)>>>;

#[derive(Clone, Default)]
pub struct Clients {
    queues: Arc<Mutex<Vec<SyncSender<Frame>>>>,
    connections: Connections,
}

impl Clients {
    pub fn connected(&self) -> usize {
        self.connections.lock().unwrap().len()
    }

    pub fn list(&self) -> Vec<Phone> {
        let connections = self.connections.lock().unwrap();
        connections
            .iter()
            .map(|(ip, since)| Phone {
                name: String::new(),
                ip: ip.to_string(),
                connected_seconds: since.elapsed().as_secs(),
                browser: true,
                report: None,
            })
            .collect()
    }

    pub fn broadcast(&self, packet: &Packet) {
        let mut clients = self.queues.lock().unwrap();
        if clients.is_empty() {
            return;
        }
        let frame = Arc::new(audio_frame(packet));
        clients.retain(|c| {
            !matches!(
                c.try_send(frame.clone()),
                Err(TrySendError::Disconnected(_))
            )
        });
    }
}

fn frame(kind: u32, value: u32, time: f64, body: impl ExactSizeIterator<Item = u8>) -> Vec<u8> {
    let len = 16 + body.len();
    let mut out = Vec::with_capacity(len + 10);
    out.push(0x82); // final binary frame
    match len {
        0..=125 => out.push(len as u8),
        126..=65535 => {
            out.push(126);
            out.extend((len as u16).to_be_bytes());
        }
        _ => {
            out.push(127);
            out.extend((len as u64).to_be_bytes());
        }
    }
    out.extend(kind.to_le_bytes());
    out.extend(value.to_le_bytes());
    out.extend(time.to_le_bytes());
    out.extend(body);
    out
}

fn audio_frame(packet: &Packet) -> Vec<u8> {
    let bytes: Vec<u8> = packet
        .samples
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    frame(0, packet.rate, packet.time_ms, bytes.into_iter())
}

pub fn serve(listener: TcpListener, key: String, clients: Clients) {
    for stream in listener.incoming().flatten() {
        let (key, clients) = (key.clone(), clients.clone());
        std::thread::spawn(move || {
            // Errors here only mean that the phone went away.
            let _ = handle(stream, &key, &clients);
        });
    }
}

/// Accepts `<page>?k=<key>`, optionally followed by other parameters.
fn is_request(path: &str, page: &str, key: &str) -> bool {
    path.strip_prefix(page)
        .and_then(|rest| rest.strip_prefix("?k="))
        .and_then(|rest| rest.strip_prefix(key))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('&'))
}

fn handle(mut stream: TcpStream, key: &str, clients: &Clients) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    // Look at the request without consuming it: the WebSocket handshake reads it again.
    let mut buf = [0u8; 8192];
    let started = Instant::now();
    let request = loop {
        let n = stream.peek(&mut buf)?;
        if n == 0 || n == buf.len() || started.elapsed() > Duration::from_secs(5) {
            return Ok(());
        }
        if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            break String::from_utf8_lossy(&buf[..n]).into_owned();
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let path = request.split_whitespace().nth(1).unwrap_or("");

    if is_request(path, "/ws", key) {
        return stream_audio(stream, clients);
    }
    let (status, body) = if is_request(path, "/", key) {
        ("200 OK", PAGE)
    } else {
        (
            "404 Not Found",
            "Open the link shown by Audio Tunnel on the PC.",
        )
    };
    let length = request.len().min(buf.len());
    stream.read_exact(&mut buf[..length])?;
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Lists a connection until it ends, however it ends.
struct Connected<'a>(&'a Connections, (IpAddr, Instant));

impl<'a> Connected<'a> {
    fn new(connections: &'a Connections, ip: IpAddr) -> Self {
        let entry = (ip, Instant::now());
        connections.lock().unwrap().push(entry);
        Connected(connections, entry)
    }
}

impl Drop for Connected<'_> {
    fn drop(&mut self) {
        let mut connections = self.0.lock().unwrap();
        if let Some(i) = connections.iter().position(|c| *c == self.1) {
            connections.remove(i);
        }
    }
}

fn stream_audio(stream: TcpStream, clients: &Clients) -> io::Result<()> {
    let writer = stream.try_clone()?;
    let mut socket = tungstenite::accept(stream).map_err(|e| io::Error::other(e.to_string()))?;
    let peer = writer.peer_addr()?.ip();

    let _connected = Connected::new(&clients.connections, peer);
    let (tx, rx) = sync_channel(QUEUE);
    clients.queues.lock().unwrap().push(tx.clone());
    std::thread::spawn(move || write_frames(writer, rx));

    // The page pings several times a second, so the read timeout spots a lost phone.
    while let Ok(message) = socket.read() {
        let received = now_ms();
        if let Message::Binary(data) = message {
            if data.len() == 8 {
                let pong = frame(1, 0, received, data.iter().copied());
                if let Err(TrySendError::Disconnected(_)) = tx.try_send(Arc::new(pong)) {
                    break;
                }
            }
        }
    }
    let _ = socket.get_ref().shutdown(std::net::Shutdown::Both);
    Ok(())
}

fn write_frames(mut stream: TcpStream, frames: Receiver<Frame>) {
    for frame in frames {
        if stream.write_all(&frame).is_err() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_links_with_the_key_are_served() {
        assert!(is_request("/?k=abc", "/", "abc"));
        assert!(is_request("/?k=abc&n=PC", "/", "abc"));
        assert!(is_request("/ws?k=abc&n=PC", "/ws", "abc"));
        for bad in [
            "/",
            "/?k=",
            "/?k=ab",
            "/?k=abcd",
            "/?n=PC&k=abc",
            "/ws?k=abc",
        ] {
            assert!(!is_request(bad, "/", "abc"), "{bad}");
        }
    }

    #[test]
    fn audio_frame_layout() {
        let samples = [1i16, -2].repeat(480);
        let f = audio_frame(&Packet {
            rate: 48000,
            time_ms: 12.5,
            samples: &samples,
        });
        assert_eq!(f[..2], [0x82, 126]);
        assert_eq!(u16::from_be_bytes([f[2], f[3]]) as usize, 16 + 480 * 4);
        assert_eq!(f.len(), 4 + 16 + 480 * 4);
        assert_eq!(f[8..12], 48000u32.to_le_bytes());
        assert_eq!(f[12..20], 12.5f64.to_le_bytes());
        assert_eq!(f[20..24], [1, 0, 254, 255]);
    }
}

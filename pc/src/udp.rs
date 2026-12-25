//! Streams audio to the phone app over UDP. The datagrams are described in
//! `mobile/modules/tunnel-audio/ios/core/TunnelCore.h`.

use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::capture::{now_ms, Packet};
use crate::engine::Phone;

/// Stereo frames per datagram; keeps it well below the usual 1500-byte limit.
const CHUNK: usize = 240;
/// The app pings four times a second.
const TIMEOUT: Duration = Duration::from_secs(3);

/// What the app says about itself twice a second. Times are -1 if unknown.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Report {
    pub name: String,
    pub paused: bool,
    pub latency_ms: f64,
    pub rtt_ms: f64,
    pub jitter_ms: f64,
    pub buffer_ms: f64,
    pub output_ms: f64,
    pub underruns: u32,
    pub lost_ms: f64,
    /// Name of the speaker or headphones.
    pub output: String,
    /// "speaker", "bluetooth", "headphones" or "other".
    pub output_kind: String,
}

struct Client {
    address: SocketAddr,
    since: Instant,
    seen: Instant,
    report: Option<Report>,
}

#[derive(Clone)]
pub struct UdpClients {
    socket: Arc<UdpSocket>,
    phones: Arc<Mutex<Vec<Client>>>,
    position: Arc<AtomicU64>,
}

#[derive(Debug, PartialEq)]
enum Request {
    Ping([u8; 8]),
    Bye,
    Report(Box<Report>),
}

fn parse(data: &[u8], key: &[u8; 8]) -> Option<Request> {
    let (kind, rest) = data.split_first_chunk::<4>()?;
    let (sent_key, rest) = rest.split_first_chunk::<8>()?;
    if sent_key != key {
        return None;
    }
    match (kind, rest.len()) {
        (b"ATP1", 8) => Some(Request::Ping(rest.try_into().ok()?)),
        (b"ATB1", 0) => Some(Request::Bye),
        (b"ATS1", _) => serde_json::from_slice(rest).ok().map(Request::Report),
        _ => None,
    }
}

fn pong(time_ms: f64, echo: [u8; 8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(24);
    out.extend(1u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(time_ms.to_le_bytes());
    out.extend(echo);
    out
}

fn audio(packet: &Packet, position: u64, samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + samples.len() * 2);
    out.extend(0u32.to_le_bytes());
    out.extend(packet.rate.to_le_bytes());
    out.extend(packet.time_ms.to_le_bytes());
    out.extend(position.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

impl UdpClients {
    pub fn new(socket: UdpSocket) -> Self {
        UdpClients {
            socket: Arc::new(socket),
            phones: Arc::default(),
            position: Arc::default(),
        }
    }

    pub fn connected(&self) -> usize {
        self.phones.lock().unwrap().len()
    }

    pub fn list(&self) -> Vec<Phone> {
        let phones = self.phones.lock().unwrap();
        phones
            .iter()
            .map(|p| Phone {
                name: p.report.as_ref().map_or(String::new(), |r| r.name.clone()),
                ip: p.address.ip().to_string(),
                connected_seconds: p.since.elapsed().as_secs(),
                browser: false,
                report: p.report.clone(),
            })
            .collect()
    }

    pub fn broadcast(&self, packet: &Packet) {
        let frames = (packet.samples.len() / 2) as u64;
        let start = self.position.fetch_add(frames, Ordering::Relaxed);
        let phones: Vec<SocketAddr> = self
            .phones
            .lock()
            .unwrap()
            .iter()
            .map(|p| p.address)
            .collect();
        if phones.is_empty() {
            return;
        }
        for (i, samples) in packet.samples.chunks(CHUNK * 2).enumerate() {
            let datagram = audio(packet, start + (i * CHUNK) as u64, samples);
            for address in &phones {
                // A phone that went away is dropped by the timeout.
                let _ = self.socket.send_to(&datagram, address);
            }
        }
    }

    /// Answers pings and keeps the list of listening phones.
    pub fn serve(&self, key: [u8; 8]) {
        let _ = self
            .socket
            .set_read_timeout(Some(Duration::from_millis(500)));
        let mut buf = [0u8; 1500];
        loop {
            // Windows reports a phone's closed port as an error here; keep going.
            if let Ok((size, address)) = self.socket.recv_from(&mut buf) {
                let received = now_ms();
                match parse(&buf[..size], &key) {
                    Some(Request::Ping(echo)) => {
                        let _ = self.socket.send_to(&pong(received, echo), address);
                        self.seen(address);
                    }
                    Some(Request::Bye) => self.remove(|p| p.address == address),
                    Some(Request::Report(report)) => {
                        let mut phones = self.phones.lock().unwrap();
                        if let Some(phone) = phones.iter_mut().find(|p| p.address == address) {
                            phone.report = Some(*report);
                        }
                    }
                    None => {}
                }
            }
            self.remove(|p| p.seen.elapsed() > TIMEOUT);
        }
    }

    fn seen(&self, address: SocketAddr) {
        let mut phones = self.phones.lock().unwrap();
        match phones.iter_mut().find(|p| p.address == address) {
            Some(phone) => phone.seen = Instant::now(),
            None => phones.push(Client {
                address,
                since: Instant::now(),
                seen: Instant::now(),
                report: None,
            }),
        }
    }

    fn remove(&self, gone: impl Fn(&Client) -> bool) {
        self.phones.lock().unwrap().retain(|p| !gone(p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

    #[test]
    fn only_the_right_key_is_accepted() {
        let ping = [b"ATP1".as_slice(), &KEY, &1.5f64.to_le_bytes()].concat();
        assert_eq!(
            parse(&ping, &KEY),
            Some(Request::Ping(1.5f64.to_le_bytes()))
        );
        assert_eq!(parse(&ping, &[0; 8]), None);
        assert_eq!(parse(&ping[..19], &KEY), None);
        assert_eq!(
            parse(&[b"ATB1".as_slice(), &KEY].concat(), &KEY),
            Some(Request::Bye)
        );
        assert_eq!(parse(b"ATB", &KEY), None);
        let report =
            |json: &str| parse(&[b"ATS1".as_slice(), &KEY, json.as_bytes()].concat(), &KEY);
        let Some(Request::Report(r)) = report(r#"{"name":"iPhone","latencyMs":20.5,"later":1}"#)
        else {
            panic!("not a report");
        };
        assert_eq!((r.name.as_str(), r.latency_ms), ("iPhone", 20.5));
        assert_eq!(report("{"), None);
    }

    #[test]
    fn capture_is_split_into_datagrams_with_positions() {
        let phone = UdpSocket::bind("127.0.0.1:0").unwrap();
        phone
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let clients = UdpClients::new(UdpSocket::bind("127.0.0.1:0").unwrap());
        clients.seen(phone.local_addr().unwrap());
        let samples = [7i16; 960];
        for _ in 0..2 {
            clients.broadcast(&Packet {
                rate: 48000,
                time_ms: 2.0,
                samples: &samples,
            });
        }
        let mut buf = [0u8; 2000];
        for position in [0u64, 240, 480, 720] {
            let size = phone.recv(&mut buf).unwrap();
            assert_eq!(size, 24 + 240 * 4);
            assert_eq!(buf[4..8], 48000u32.to_le_bytes());
            assert_eq!(buf[16..24], position.to_le_bytes());
            assert_eq!(buf[24..26], [7, 0]);
        }
    }
}

//! The link in the QR code: this PC's address, the key and the PC's name.

use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;

pub const PORT: u16 = 47800;

/// Where the key and the settings are kept.
pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("audio-tunnel")
}

/// The address of this PC on the network that holds the default route.
pub fn local_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    // Connecting a UDP socket only picks a route; nothing is sent.
    socket.connect("192.0.2.1:9").ok()?;
    socket.local_addr().ok().map(|a| a.ip())
}

pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn url(ip: IpAddr, key: &str) -> String {
    let name = percent_encode(&computer_name());
    format!("http://{ip}:{PORT}/?k={key}&n={name}")
}

/// The key in the link. It is kept between runs so that phones can reconnect.
pub fn load_key() -> [u8; 8] {
    let file = data_dir().join("key.bin");
    if let Some(key) = std::fs::read(&file).ok().and_then(|k| k.try_into().ok()) {
        return key;
    }
    let mut key = [0u8; 8];
    getrandom::fill(&mut key).expect("system random generator");
    let saved = std::fs::create_dir_all(data_dir()).and_then(|()| std::fs::write(&file, key));
    if let Err(e) = saved {
        eprintln!("Could not save the key: {e}. The link will change on the next start.");
    }
    key
}

/// A QR code as an SVG path on a grid of `size` by `size` modules.
pub fn qr(text: &str) -> (usize, String) {
    let code = qrcode::QrCode::new(text).expect("a short link fits a QR code");
    let size = code.width();
    let path = code
        .to_colors()
        .iter()
        .enumerate()
        .filter(|(_, color)| **color == qrcode::Color::Dark)
        .map(|(i, _)| format!("M{} {}h1v1h-1z", i % size, i / size))
        .collect();
    (size, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_in_the_link() {
        assert_eq!(percent_encode("My-PC_1"), "My-PC_1");
        assert_eq!(percent_encode("ПК &1"), "%D0%9F%D0%9A%20%261");
    }

    #[test]
    fn qr_starts_with_a_finder_pattern() {
        let (size, path) = qr("http://192.168.1.15:47800/?k=0123456789abcdef&n=PC");
        assert!(size >= 21);
        assert!(path.starts_with("M0 0h1v1h-1zM1 0h1v1h-1z"));
    }
}

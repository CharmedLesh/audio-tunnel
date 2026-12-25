//! What the user chose, and the phones that were connected before.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::link::data_dir;

const RECENT: usize = 3;

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Uk,
    Ru,
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recent {
    pub name: String,
    pub ip: String,
    /// Unix time in seconds.
    pub last_seen: u64,
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub play_on_pc: bool,
    pub recent: Vec<Recent>,
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read(data_dir().join("settings.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let data = serde_json::to_vec_pretty(self).expect("plain data");
        let saved = std::fs::create_dir_all(data_dir())
            .and_then(|()| std::fs::write(data_dir().join("settings.json"), data));
        if let Err(e) = saved {
            eprintln!("Could not save the settings: {e}");
        }
    }

    /// Puts a phone at the top of the list of recent ones.
    pub fn remember(&mut self, name: &str, ip: &str) {
        self.recent.retain(|r| r.ip != ip);
        self.recent.insert(
            0,
            Recent {
                name: name.to_owned(),
                ip: ip.to_owned(),
                last_seen: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |t| t.as_secs()),
            },
        );
        self.recent.truncate(RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_phones_are_unique_and_limited() {
        let mut s = Settings::default();
        for ip in ["1", "2", "3", "1", "4"] {
            s.remember("Phone", ip);
        }
        let ips: Vec<_> = s.recent.iter().map(|r| r.ip.as_str()).collect();
        assert_eq!(ips, ["4", "1", "3"]);
    }

    #[test]
    fn missing_and_unknown_fields_are_fine() {
        let s: Settings = serde_json::from_str(r#"{"language":"ru","later":1}"#).unwrap();
        assert_eq!((s.language, s.theme), (Language::Ru, Theme::System));
        let s: Settings = serde_json::from_str(r#"{"language":"uk"}"#).unwrap();
        assert_eq!(s.language, Language::Uk);
    }
}

//! Persistent settings, stored as JSON in the app config directory.
//!
//! The player name is deliberately *not* stored here: squeezelite owns it via
//! its `-N` name file so that renames made in LMS persist (see `player.rs`).

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 2;
pub const DEFAULT_HTTP_PORT: u16 = 9000;
const CONFIG_FILE: &str = "config.json";
pub const NAME_FILE: &str = "player-name";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    /// LMS web/JSON port (not the slimproto port, which is always 3483).
    pub port: u16,
}

impl Server {
    pub fn material_base_url(&self) -> String {
        format!("http://{}:{}/Material", self.host, self.port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    /// When true, use discovery on launch and let the user pick from what was found.
    pub autodetect: bool,
    /// The server to connect to. With autodetect on this is the last one picked.
    pub server: Option<Server>,
    /// Start squeezelite when the app launches.
    pub start_player: bool,
    /// Fixed MAC address so LMS sees the same player across restarts and renames.
    pub mac: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            autodetect: true,
            server: None,
            start_player: true,
            mac: random_mac(),
        }
    }
}

/// Result of loading config: the config itself plus a player name recovered
/// from a v1 config file, which the caller should seed into the name file.
#[derive(Debug, Default)]
pub struct Loaded {
    pub config: Config,
    pub legacy_name: Option<String>,
}

/// Shape of the v1 (Tauri 1 / Vue) config file.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigV1 {
    file_spec_version: u32,
    client: ClientV1,
    server: ServerV1,
}

#[derive(Deserialize)]
struct ClientV1 {
    autostart: bool,
    name: String,
}

#[derive(Deserialize)]
struct ServerV1 {
    autodetect: bool,
    host: String,
    // v1 stored this as either a number or a string depending on code path.
    port: serde_json::Value,
}

impl Config {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join(CONFIG_FILE)
    }

    /// Load config from `dir`, migrating from v1 if needed. Missing or
    /// unreadable files yield defaults; they never fail app start.
    pub fn load(dir: &Path) -> Loaded {
        let Ok(text) = fs::read_to_string(Self::path(dir)) else {
            return Loaded::default();
        };
        Self::parse(&text).unwrap_or_else(|| {
            log::warn!("config file unreadable, using defaults");
            Loaded::default()
        })
    }

    fn parse(text: &str) -> Option<Loaded> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        if value.get("fileSpecVersion").and_then(|v| v.as_u64()) == Some(1) {
            let v1: ConfigV1 = serde_json::from_value(value).ok()?;
            return Some(Self::from_v1(v1));
        }
        let mut config: Config = serde_json::from_value(value).ok()?;
        if !is_valid_mac(&config.mac) {
            config.mac = random_mac();
        }
        Some(Loaded {
            config,
            legacy_name: None,
        })
    }

    fn from_v1(v1: ConfigV1) -> Loaded {
        debug_assert_eq!(v1.file_spec_version, 1);
        let port = match &v1.server.port {
            serde_json::Value::Number(n) => n.as_u64().and_then(|p| u16::try_from(p).ok()),
            serde_json::Value::String(s) => s.trim().parse().ok(),
            _ => None,
        }
        .unwrap_or(DEFAULT_HTTP_PORT);
        let host = v1.server.host.trim().to_string();
        let name = v1.client.name.trim().to_string();
        Loaded {
            config: Config {
                autodetect: v1.server.autodetect,
                server: (!host.is_empty()).then_some(Server { host, port }),
                start_player: v1.client.autostart,
                ..Config::default()
            },
            legacy_name: (!name.is_empty()).then_some(name),
        }
    }

    /// Write atomically (temp file + rename) so a crash can't leave half a file.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{CONFIG_FILE}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, Self::path(dir))
    }
}

/// A random locally-administered unicast MAC, e.g. `02:1a:2b:3c:4d:5e`.
pub fn random_mac() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::time::{SystemTime, UNIX_EPOCH};

    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    let bytes = hasher.finish().to_be_bytes();
    // First octet: set "locally administered" bit, clear "multicast" bit.
    let first = (bytes[0] | 0x02) & 0xfe;
    format!(
        "{first:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
    )
}

pub fn is_valid_mac(mac: &str) -> bool {
    let parts: Vec<&str> = mac.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_v1_with_numeric_port() {
        let text = r#"{"fileSpecVersion":1,"client":{"autostart":false,"name":"Study"},
                       "server":{"autodetect":false,"host":"10.0.0.5","port":9002}}"#;
        let loaded = Config::parse(text).unwrap();
        assert_eq!(loaded.legacy_name.as_deref(), Some("Study"));
        assert!(!loaded.config.start_player);
        assert!(!loaded.config.autodetect);
        assert_eq!(
            loaded.config.server,
            Some(Server {
                host: "10.0.0.5".into(),
                port: 9002
            })
        );
        assert!(is_valid_mac(&loaded.config.mac));
    }

    #[test]
    fn migrates_v1_with_string_port_and_empty_host() {
        let text = r#"{"fileSpecVersion":1,"client":{"autostart":true,"name":"Lyrion Minim"},
                       "server":{"autodetect":true,"host":"","port":"9000"}}"#;
        let loaded = Config::parse(text).unwrap();
        assert_eq!(loaded.config.server, None);
        assert!(loaded.config.autodetect);
    }

    #[test]
    fn round_trips_and_fills_missing_fields() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            server: Some(Server {
                host: "lms.local".into(),
                port: 9000,
            }),
            ..Config::default()
        };
        config.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).config, config);

        let partial = Config::parse(r#"{"version":2,"autodetect":false}"#).unwrap();
        assert!(!partial.config.autodetect);
        assert!(partial.config.start_player);
        assert!(is_valid_mac(&partial.config.mac));
    }

    #[test]
    fn garbage_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(Config::path(dir.path()), "not json").unwrap();
        assert!(Config::load(dir.path()).config.autodetect);
    }

    #[test]
    fn random_mac_is_local_unicast() {
        for _ in 0..50 {
            let mac = random_mac();
            assert!(is_valid_mac(&mac), "{mac}");
            let first = u8::from_str_radix(&mac[..2], 16).unwrap();
            assert_eq!(first & 0x03, 0x02, "{mac}");
        }
    }
}

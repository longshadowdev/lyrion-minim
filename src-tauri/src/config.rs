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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Player window size, behaviour and appearance.
    pub window: WindowPrefs,
    /// Check GitHub Releases for a new version in the background.
    pub check_for_updates: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizePreset {
    Portrait,
    Landscape,
    /// Whatever the user last resized to (see `WindowPrefs::custom_size`).
    Custom,
}

impl SizePreset {
    /// Logical size in points/DIPs. `Custom` has no fixed size.
    pub fn size(self) -> Option<(f64, f64)> {
        match self {
            SizePreset::Portrait => Some((440.0, 710.0)),
            SizePreset::Landscape => Some((940.0, 580.0)),
            SizePreset::Custom => None,
        }
    }
}

pub const DEFAULT_OPACITY: u8 = 97;
pub const MIN_OPACITY: u8 = 30;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPrefs {
    pub preset: SizePreset,
    pub custom_size: Option<(f64, f64)>,
    pub resizable: bool,
    /// Detached from the tray: stays open on blur, can be dragged, and
    /// reopens where it was left.
    pub floating: bool,
    /// Logical top-left position, remembered while floating.
    pub position: Option<(f64, f64)>,
    /// Percent, MIN_OPACITY..=100.
    pub opacity: u8,
}

impl Default for WindowPrefs {
    fn default() -> Self {
        Self {
            preset: SizePreset::Portrait,
            custom_size: None,
            resizable: false,
            floating: false,
            position: None,
            opacity: DEFAULT_OPACITY,
        }
    }
}

impl WindowPrefs {
    /// The logical size the window should have.
    pub fn size(&self) -> (f64, f64) {
        self.preset
            .size()
            .or(self.custom_size)
            .unwrap_or_else(|| SizePreset::Portrait.size().unwrap_or_default())
    }

    pub fn opacity(&self) -> u8 {
        self.opacity.clamp(MIN_OPACITY, 100)
    }

    /// Record a size the window was resized to. A size that matches the
    /// current preset (e.g. our own `set_size`) is not a user resize.
    /// Returns true if the prefs changed.
    pub fn record_resize(&mut self, width: f64, height: f64) -> bool {
        let (w, h) = self.size();
        if (w - width).abs() < 2.0 && (h - height).abs() < 2.0 {
            return false;
        }
        self.preset = SizePreset::Custom;
        self.custom_size = Some((width.round(), height.round()));
        true
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            autodetect: true,
            server: None,
            start_player: true,
            mac: random_mac(),
            window: WindowPrefs::default(),
            check_for_updates: true,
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
    fn window_prefs_default_when_missing() {
        // A config written before window prefs existed.
        let loaded =
            Config::parse(r#"{"version":2,"autodetect":true,"mac":"02:00:00:00:00:01"}"#).unwrap();
        assert_eq!(loaded.config.window, WindowPrefs::default());
        assert_eq!(loaded.config.window.size(), (440.0, 710.0));
        assert_eq!(loaded.config.window.opacity(), DEFAULT_OPACITY);
    }

    #[test]
    fn resize_to_preset_size_is_ignored() {
        let mut prefs = WindowPrefs::default();
        assert!(!prefs.record_resize(440.4, 709.2));
        assert_eq!(prefs.preset, SizePreset::Portrait);

        assert!(prefs.record_resize(500.3, 720.0));
        assert_eq!(prefs.preset, SizePreset::Custom);
        assert_eq!(prefs.size(), (500.0, 720.0));

        prefs.preset = SizePreset::Landscape;
        assert_eq!(prefs.size(), (940.0, 580.0));
        // Custom size is remembered for when the user resizes again.
        assert_eq!(prefs.custom_size, Some((500.0, 720.0)));
    }

    #[test]
    fn custom_without_size_falls_back_and_opacity_clamps() {
        let prefs = WindowPrefs {
            preset: SizePreset::Custom,
            custom_size: None,
            opacity: 5,
            ..WindowPrefs::default()
        };
        assert_eq!(prefs.size(), (440.0, 710.0));
        assert_eq!(prefs.opacity(), MIN_OPACITY);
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

//! The bundled squeezelite player, owned and supervised by Rust.
//!
//! Identity: squeezelite gets a fixed MAC (`-m`) and a name file (`-N`).
//! LMS identifies the player by MAC, and renames made in LMS are written back
//! to the name file by squeezelite, so they survive restarts.

use crate::config::{Config, NAME_FILE};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Runtime};
use tauri_plugin_shell::process::{CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;

const SIDECAR: &str = "lyrion-minim-squeezelite";

#[derive(Default)]
pub struct Player {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    child: Option<CommandChild>,
    /// Bumped on every start so exit events from an old process are ignored.
    generation: u64,
}

impl Player {
    pub fn is_running(&self) -> bool {
        self.lock().child.is_some()
    }

    /// Start squeezelite if it isn't already running.
    /// `on_exit` is called if the process exits without us stopping it.
    pub fn start<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        config: &Config,
        config_dir: &Path,
        on_exit: impl Fn(&AppHandle<R>) + Send + 'static,
    ) -> Result<(), String> {
        let mut inner = self.lock();
        if inner.child.is_some() {
            return Ok(());
        }

        let args = squeezelite_args(config, &config_dir.join(NAME_FILE));
        log::info!("starting squeezelite {args:?}");
        let (mut events, child) = app
            .shell()
            .sidecar(SIDECAR)
            .map_err(|e| format!("squeezelite not found: {e}"))?
            .args(&args)
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("couldn't start squeezelite: {e}"))?;

        inner.generation += 1;
        let generation = inner.generation;
        log::info!("squeezelite running, pid {}", child.pid());
        inner.child = Some(child);
        drop(inner);

        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(event) = events.recv().await {
                match event {
                    CommandEvent::Stdout(line) | CommandEvent::Stderr(line) => {
                        log::info!("squeezelite: {}", String::from_utf8_lossy(&line).trim_end());
                    }
                    CommandEvent::Error(err) => log::warn!("squeezelite: {err}"),
                    CommandEvent::Terminated(status) => {
                        log::warn!("squeezelite exited: {status:?}");
                        break;
                    }
                    _ => {}
                }
            }
            let player = crate::state(&app).player();
            let unexpected = {
                let mut inner = player.lock();
                let current = inner.generation == generation && inner.child.is_some();
                if current {
                    inner.child = None;
                }
                current
            };
            if unexpected {
                on_exit(&app);
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(child) = self.lock().child.take() {
            log::info!("stopping squeezelite, pid {}", child.pid());
            if let Err(err) = child.kill() {
                log::warn!("couldn't stop squeezelite: {err}");
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A panic while holding this lock can't leave Inner inconsistent.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn squeezelite_args(config: &Config, name_file: &Path) -> Vec<String> {
    let mut args = vec![
        "-N".into(),
        name_file.to_string_lossy().into_owned(),
        "-m".into(),
        config.mac.clone(),
        "-M".into(),
        model_name().into(),
    ];
    // Without -s squeezelite runs its own discovery; pin it to the server the
    // UI is showing so both agree on multi-server networks.
    if let Some(server) = &config.server {
        args.push("-s".into());
        args.push(server.host.clone());
    }
    args
}

fn model_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "SqueezeLiteMac"
    } else if cfg!(target_os = "windows") {
        "SqueezeLiteWindows"
    } else {
        "SqueezeLiteLinux"
    }
}

/// Make sure the name file exists before squeezelite first runs, seeded with
/// `preferred` (e.g. a name migrated from v1) or the machine's hostname.
/// An existing file is left alone: it holds the name LMS last set.
pub fn seed_name_file(config_dir: &Path, preferred: Option<&str>) -> std::io::Result<PathBuf> {
    let path = config_dir.join(NAME_FILE);
    if !path.exists() {
        let name = preferred
            .map(str::to_owned)
            .unwrap_or_else(default_player_name);
        fs::create_dir_all(config_dir)?;
        fs::write(&path, name)?;
    }
    Ok(path)
}

pub fn default_player_name() -> String {
    let host = gethostname::gethostname().to_string_lossy().into_owned();
    // Drop ".local" / domain suffixes: "Marks-MacBook.local" -> "Marks-MacBook".
    let short = host.split('.').next().unwrap_or_default().trim();
    if short.is_empty() {
        "Lyrion Minim".into()
    } else {
        short.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Server;

    #[test]
    fn args_pin_server_when_known() {
        let mut config = Config {
            mac: "02:00:00:00:00:01".into(),
            ..Config::default()
        };
        let name = Path::new("/tmp/name");
        let args = squeezelite_args(&config, name);
        assert!(!args.contains(&"-s".to_string()));
        assert!(!args.contains(&"-n".to_string()), "-n conflicts with -N");

        config.server = Some(Server {
            host: "10.0.0.2".into(),
            port: 9000,
        });
        let args = squeezelite_args(&config, name);
        let s = args.iter().position(|a| a == "-s").unwrap();
        assert_eq!(args[s + 1], "10.0.0.2");
        let m = args.iter().position(|a| a == "-m").unwrap();
        assert_eq!(args[m + 1], "02:00:00:00:00:01");
    }

    #[test]
    fn name_file_seeded_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = seed_name_file(dir.path(), Some("Study")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Study");
        // LMS renamed the player; a later launch must not overwrite it.
        fs::write(&path, "Office").unwrap();
        seed_name_file(dir.path(), Some("Study")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Office");
    }

    #[test]
    fn hostname_default_is_nonempty() {
        assert!(!default_player_name().is_empty());
    }
}

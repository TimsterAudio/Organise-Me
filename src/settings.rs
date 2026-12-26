//! This computer's settings, never synced (a calendar's private address and
//! the share's details stay here).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::shares::Share;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where the to-dos are kept; empty for the usual place.
    pub data_dir: String,
    /// The master folder to keep in step with, if it's a folder this computer
    /// can already see.
    pub sync_folder: String,
    /// Or a Windows share to connect to, and the folder inside it.
    pub share: Option<Share>,
    pub share_subfolder: String,
    /// Private iCal addresses.
    pub calendars: Vec<String>,
    /// "light", "dark" or empty to follow the computer.
    pub theme: String,
    pub widget_on_top: bool,
}

/// The folder for settings, locks and sync state. `ORGANISE_ME_HOME` moves
/// everything, for testing.
pub fn home() -> PathBuf {
    match std::env::var_os("ORGANISE_ME_HOME") {
        Some(h) => PathBuf::from(h),
        None => dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("organise-me"),
    }
}

/// Write beside, then rename; readable only by this user.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(&tmp)?.write_all(bytes)?;
    fs::rename(&tmp, path)
}

impl Settings {
    fn path() -> PathBuf {
        home().join("settings.json")
    }

    /// The settings, and what was wrong if the file couldn't be read.
    pub fn load() -> (Settings, Option<String>) {
        let path = Self::path();
        match fs::read(&path) {
            Ok(b) => match serde_json::from_slice(&b) {
                Ok(s) => (s, None),
                Err(e) => {
                    let _ = fs::copy(&path, path.with_extension("bad"));
                    (
                        Settings::default(),
                        Some(format!("The settings file couldn't be read: {e}")),
                    )
                }
            },
            Err(_) => (Settings::default(), None),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_private(&Self::path(), &bytes).map_err(|e| format!("Couldn't save settings: {e}"))
    }

    pub fn data_dir(&self) -> PathBuf {
        if self.data_dir.trim().is_empty() {
            match std::env::var_os("ORGANISE_ME_HOME") {
                Some(_) => home().join("data"),
                None => dirs::data_dir()
                    .unwrap_or_else(home)
                    .join("organise-me")
                    .join("data"),
            }
        } else {
            PathBuf::from(self.data_dir.trim())
        }
    }
}

/// Held while running, so there's one window, one widget and one syncer.
pub fn lock(name: &str) -> Option<fs::File> {
    let _ = fs::create_dir_all(home());
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home().join(format!("{name}.lock")))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

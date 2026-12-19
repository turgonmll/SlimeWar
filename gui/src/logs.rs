//! The 2007 log files: one log per game (the computer's thoughts) and
//! wonlog.txt (one line per finished game).
//! Linux: ~/.local/state/slimewar/   Windows: %LOCALAPPDATA%\SlimeWar\
//! Android: the app's own storage (see set_state_dir).

use std::fs::{OpenOptions, create_dir_all};
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Use this folder for the logs (Android: the app's own storage).
pub fn set_state_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

pub fn state_dir() -> Option<PathBuf> {
    if let Some(d) = DIR.get() {
        return Some(d.clone());
    }
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("SlimeWar"));
    }
    if let Some(d) = std::env::var_os("XDG_STATE_HOME").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d).join("slimewar"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state/slimewar"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn append(path: &PathBuf, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{text}");
    }
}

/// The log of the current game: log/<unix time>logfile.txt, as in 2007.
#[derive(Default)]
pub struct GameLog {
    path: Option<PathBuf>,
}

impl GameLog {
    pub fn start() -> GameLog {
        let path = state_dir().map(|d| d.join("log").join(format!("{}logfile.txt", now())));
        let log = GameLog { path };
        log.line(&format!("SlimeWar {} (Rust window)", env!("CARGO_PKG_VERSION")));
        log
    }

    pub fn line(&self, text: &str) {
        if let Some(p) = &self.path {
            append(p, text);
        }
    }
}

pub fn wonlog(line: &str) {
    if let Some(d) = state_dir() {
        append(&d.join("wonlog.txt"), line);
    }
}

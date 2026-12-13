//! What the overlay keeps between runs: the settings and the last known
//! limits, in the data folder.

use serde::{Deserialize, Serialize};

pub fn data_dir() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    // Debug builds keep their own data, so tests never touch the real overlay's.
    let name = if cfg!(debug_assertions) { "claude-overlay-dev" } else { "claude-overlay" };
    let p = std::path::PathBuf::from(base).join(name);
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Writes a file whole or not at all: if the process dies mid-write, the old
/// file stays (a cut-off one would load as defaults and lose the settings).
fn write_whole(path: &std::path::Path, text: String) {
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub lang: u8,     // 0 hr, 1 en
    pub theme: u8,    // 0 system, 1 dark, 2 light
    pub corner: u8,   // 0 tl, 1 tr, 2 bl, 3 br
    pub answer: bool, // answer questions / permissions in the overlay
    pub wait: u8,     // 0 = 2 min, 1 = 5 min, 2 = 10 min (capped to 590 s by the hook)
    pub sound: bool,
    pub expanded: bool,
    pub click_through: bool,
    pub opacity_pct: u8, // background opacity, 30..=100
    pub blur: bool, // no longer used (blur follows opacity); kept so saved settings stay the same
    // Notifications: a glow around the overlay (plus `sound`) when ...
    pub notify_ask: bool,  // ... a session asks something
    pub notify_done: bool, // ... a session finishes or fails
    pub limit_warn: bool,  // ... a limit passes 80 % and 90 %
    pub limit_eta: bool,   // estimate when the 5-hour limit runs out
    // Sessions
    pub show_duration: bool,
    pub show_title: bool, // name a session by its title in the app (falls back to the folder)
    pub stuck: u8, // warn when a working session is silent: 0 off, 1 = 5, 2 = 10, 3 = 20 min
    // Window
    pub free_move: bool,          // drag anywhere instead of a fixed corner
    pub pos: Option<(i32, i32)>,  // (x, anchor y) while free_move
    pub pos_bottom: bool,         // anchor y is the bottom edge (window grows upwards)
    pub hotkey: u8,               // 0 off, 1 Ctrl+Alt+C, 2 Ctrl+Shift+Space
    pub hide_fullscreen: u8,      // 0 off, 1 hide but still show questions, 2 hide everything
    pub compact: u8,              // collapsed view: 0 the most important session, 1 every active one
    pub order: u8,                // session list: 0 fixed (order they started), 1 by state
    pub done_keep: u8,            // drop finished sessions after 0 = 5, 1 = 15, 2 = 60 min, 3 = 3 h
    pub width: u8,                // 0 narrow, 1 normal, 2 wide
    pub zoom: u8,                 // 0 = 100 %, 1 = 115 %, 2 = 130 %
    pub weekly: u8,               // weekly limit: 0 hidden, 1 expanded view, 2 also collapsed
    pub auto_collapse: u8,        // collapse after the mouse left: 0 off, 1 = 30 s, 2 = 1 min, 3 = 2 min
    pub filter: u8,               // 0 all, 1 VS Code, 2 Desktop, 3 CLI
    pub next_steps: bool,         // answer Claude's end-of-turn suggestions too
    pub anim_fps: u8,             // spinner frame rate: 0 = 60, 1 = 30, 2 = 15
    pub anim_off: bool,           // no animations at all (spinners, pulsing dots, transitions)
    pub check_updates: bool,      // ask GitHub for a new version once a day
    pub auto_update: bool,        // install it by itself while no session works or waits
    pub update_checked: i64,      // unix time of the last check
    pub update_dismissed: String, // the version whose banner was closed
    pub whats_new_pending: bool,  // show "What's new" once (set by an update)
    pub last_version: String,     // the version that ran last (a repair of the same one shows nothing)
}

impl Default for Settings {
    fn default() -> Self {
        Settings { lang: 1, theme: 1, corner: 1, answer: true, wait: 1, sound: true, expanded: true, click_through: false, opacity_pct: 75, blur: false,
            notify_ask: true, notify_done: true, limit_warn: true, limit_eta: true,
            show_duration: true, show_title: false, stuck: 2, free_move: false, pos: None, pos_bottom: false,
            hotkey: 1, hide_fullscreen: 1, compact: 1, order: 0, done_keep: 2, width: 1, zoom: 0, weekly: 1, auto_collapse: 0, filter: 0, next_steps: true, anim_fps: 0, anim_off: false,
            check_updates: true, auto_update: false, update_checked: 0, update_dismissed: String::new(), whats_new_pending: false, last_version: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(data_dir().join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            write_whole(&data_dir().join("settings.json"), t);
        }
    }
    pub fn glass(&self) -> f32 {
        self.opacity_pct.clamp(30, 100) as f32 / 100.0
    }
    pub fn wait_secs(&self) -> u64 {
        match self.wait {
            0 => 120,
            1 => 300,
            _ => 590,
        }
    }
    pub fn done_keep_secs(&self) -> u64 {
        [300, 900, 3600, 3 * 3600][self.done_keep.min(3) as usize]
    }
    pub fn collapse_secs(&self) -> Option<u64> {
        [None, Some(30), Some(60), Some(120)][self.auto_collapse.min(3) as usize]
    }
    pub fn width_px(&self) -> f32 {
        [300.0, 340.0, 400.0][self.width.min(2) as usize]
    }
    pub fn zoom_factor(&self) -> f32 {
        [1.0, 1.15, 1.3][self.zoom.min(2) as usize]
    }
    pub fn spin_fps(&self) -> i32 {
        [60, 30, 15][self.anim_fps.min(2) as usize]
    }
    pub fn stuck_secs(&self) -> Option<u64> {
        match self.stuck {
            1 => Some(300),
            2 => Some(600),
            3 => Some(1200),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Window {
    pub pct: f64,
    pub resets_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Limits {
    pub five: Option<Window>,
    pub seven: Option<Window>,
    pub updated: Option<i64>,
    /// Highest warning already given (0, 80, 90) per window, keyed by its reset time.
    #[serde(default)]
    pub warned: [(i64, u8); 2],
}

impl Limits {
    pub fn load() -> Self {
        std::fs::read_to_string(data_dir().join("limits.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string(self) {
            write_whole(&data_dir().join("limits.json"), t);
        }
    }
}

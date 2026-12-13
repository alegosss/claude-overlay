//! Update check and the built-in updater.
//!
//! Once a day (and on "Check now") the overlay asks GitHub for the latest
//! release. "Update" downloads its exe, checks it against the SHA-256 the
//! release gives, and starts it with `--update`: that copy installs itself
//! over this one without a window (setup.rs) and starts the overlay again.

use crate::{AppWindow, Shared, schedule_refresh};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

const LATEST: &str = "https://api.github.com/repos/alegosss/claude-overlay/releases/latest";
pub const RELEASES: &str = "https://github.com/alegosss/claude-overlay/releases";
const ASSET: &str = "claude-overlay.exe";
/// Checked again after this long.
pub const EVERY_SECS: i64 = 24 * 3600;

#[derive(Clone, Default, PartialEq)]
pub struct Release {
    pub version: String,
    /// The first few points of the release notes.
    pub notes: Vec<String>,
    pub page: String,
    asset: String,
    sha256: String,
}

#[derive(Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading(u64, u64),
    Installing,
    Error(String),
}

#[derive(Default)]
pub struct Update {
    pub status: Status,
    pub release: Option<Release>,
}

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Debug builds can point at a local test server.
fn latest_url() -> String {
    if cfg!(debug_assertions)
        && let Ok(u) = std::env::var("CLAUDE_OVERLAY_UPDATE_URL")
    {
        return u;
    }
    LATEST.into()
}

/// "0.10.1" > "0.9.3"; anything after a "-" is ignored.
pub fn newer(a: &str, b: &str) -> bool {
    let nums = |v: &str| -> Vec<u64> { v.trim_start_matches('v').split('-').next().unwrap_or("").split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    nums(a) > nums(b)
}

fn parse(v: &Value) -> Result<Release, String> {
    let version = v["tag_name"].as_str().ok_or("No version in the release")?.trim_start_matches('v').to_string();
    let body = v["body"].as_str().unwrap_or("");
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(ASSET)))
        .ok_or("The release has no claude-overlay.exe")?;
    // The checksum: GitHub's own digest of the file, and/or the line in our
    // release notes ("SHA-256 of `claude-overlay.exe`: `…`"). They must agree.
    let from_github = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase);
    let from_notes = body
        .lines()
        .filter(|l| l.contains("SHA-256"))
        .flat_map(|l| l.split(|c: char| !c.is_ascii_hexdigit()))
        .find(|w| w.len() == 64)
        .map(str::to_ascii_lowercase);
    let sha256 = match (from_github, from_notes) {
        (Some(a), Some(b)) if a != b => return Err("The release's checksums disagree".into()),
        (Some(a), _) | (None, Some(a)) => a,
        (None, None) => return Err("The release has no checksum".into()),
    };
    let notes = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- "))
        .map(|l| l.replace("**", "").replace('`', ""))
        .take(4)
        .collect();
    Ok(Release {
        version,
        notes,
        page: v["html_url"].as_str().unwrap_or(RELEASES).into(),
        asset: asset["browser_download_url"].as_str().ok_or("No download address")?.into(),
        sha256,
    })
}

/// Asks GitHub for the latest release. `manual`: show an error if it fails
/// (a background check fails quietly and tries again later).
pub fn check(state: &Shared, weak: &slint::Weak<AppWindow>, manual: bool) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let (state, weak) = (state.clone(), weak.clone());
    {
        let mut st = state.lock().unwrap();
        if manual {
            st.update.status = Status::Checking;
        }
    }
    schedule_refresh(weak.clone(), state.clone());
    std::thread::spawn(move || {
        let result = crate::net::get(&latest_url(), "application/vnd.github+json", |_, _| true)
            .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()))
            .and_then(|v| parse(&v));
        {
            let mut st = state.lock().unwrap();
            st.settings.update_checked = crate::model::now_unix();
            st.settings.save();
            match result {
                Ok(r) if newer(&r.version, env!("CARGO_PKG_VERSION")) => {
                    st.update.status = Status::Available;
                    st.update.release = Some(r);
                }
                Ok(_) => {
                    st.update.status = Status::UpToDate;
                    st.update.release = None;
                }
                Err(e) if manual => {
                    st.update.status = Status::Error(e);
                    st.update.release = None;
                }
                Err(_) => {
                    if st.update.status == Status::Checking {
                        st.update.status = Status::Idle;
                    }
                }
            }
        }
        BUSY.store(false, Ordering::SeqCst);
        schedule_refresh(weak, state);
    });
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Downloads and checks the new version, then hands over to it.
pub fn install(state: &Shared, weak: &slint::Weak<AppWindow>) {
    let Some(rel) = state.lock().unwrap().update.release.clone() else { return };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    CANCEL.store(false, Ordering::SeqCst);
    let (state, weak) = (state.clone(), weak.clone());
    state.lock().unwrap().update.status = Status::Downloading(0, 0);
    schedule_refresh(weak.clone(), state.clone());
    std::thread::spawn(move || {
        let mut shown = 0u64;
        let got = crate::net::get(&rel.asset, "application/octet-stream", |read, total| {
            // Redraw about every 256 KB, not for every packet.
            if read - shown >= 256 * 1024 || read == total {
                shown = read;
                state.lock().unwrap().update.status = Status::Downloading(read, total);
                schedule_refresh(weak.clone(), state.clone());
            }
            !CANCEL.load(Ordering::SeqCst)
        });
        let ready = got.and_then(|bytes| {
            if crate::net::sha256(&bytes) != rel.sha256 {
                return Err("The download didn't match its checksum, so nothing was changed.".into());
            }
            state.lock().unwrap().update.status = Status::Installing;
            schedule_refresh(weak.clone(), state.clone());
            let dir = std::env::temp_dir().join("claude-overlay-update");
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let exe = dir.join(ASSET);
            std::fs::write(&exe, &bytes).map_err(|e| e.to_string())?;
            std::process::Command::new(&exe).arg("--update").env_remove("SLINT_SCALE_FACTOR").spawn().map_err(|e| e.to_string())?;
            Ok(())
        });
        BUSY.store(false, Ordering::SeqCst);
        match ready {
            // The new copy takes over: this one steps aside.
            Ok(()) => {
                let _ = slint::invoke_from_event_loop(|| {
                    crate::tray::remove();
                    let _ = slint::quit_event_loop();
                });
            }
            Err(e) => {
                state.lock().unwrap().update.status = if e == "Cancelled" { Status::Available } else { Status::Error(e) };
                schedule_refresh(weak, state);
            }
        }
    });
}

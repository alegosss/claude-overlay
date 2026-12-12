//! Which sessions have Remote Control turned on, from two places:
//! - Claude Code itself: %USERPROFILE%\.claude\sessions\<pid>.json for each
//!   running session, with `bridgeSessionId` while Remote Control is connected
//!   (VS Code, desktop app and terminal alike);
//! - the Claude desktop app: one file per session under
//!   %APPDATA%\Claude\claude-code-sessions with `remoteControlUserEnabled`.
//! A background thread re-reads only the files that changed.

use crate::{AppWindow, Shared, schedule_refresh};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u8) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth > 0 {
            walk(&p, out, depth - 1);
        } else if p.extension().is_some_and(|x| x == "json")
            && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("local_"))
        {
            out.push(p);
        }
    }
}

pub fn start(state: Shared, weak: slint::Weak<AppWindow>) {
    let Ok(appdata) = std::env::var("APPDATA") else { return };
    let root = PathBuf::from(appdata).join("Claude").join("claude-code-sessions");
    let live = std::env::var("USERPROFILE").map(|h| PathBuf::from(h).join(".claude").join("sessions")).unwrap_or_default();
    std::thread::spawn(move || {
        // file -> (modified, session ids with Remote Control on)
        let mut cache: HashMap<PathBuf, (SystemTime, Vec<String>)> = HashMap::new();
        loop {
            let mut files = Vec::new();
            walk(&root, &mut files, 3);
            if let Ok(rd) = std::fs::read_dir(&live) {
                files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")));
            }
            let day_ago = SystemTime::now() - Duration::from_secs(24 * 3600);
            let mut on: HashSet<String> = HashSet::new();
            for f in files {
                let Ok(m) = std::fs::metadata(&f).and_then(|m| m.modified()) else { continue };
                if m < day_ago {
                    continue; // old sessions are not running
                }
                let ids = match cache.get(&f) {
                    Some((t, ids)) if *t == m => ids.clone(),
                    _ => {
                        let ids = read(&f);
                        cache.insert(f.clone(), (m, ids.clone()));
                        ids
                    }
                };
                on.extend(ids);
            }
            let changed = {
                let mut st = state.lock().unwrap();
                if st.rc_ids != on {
                    st.rc_ids = on;
                    true
                } else {
                    false
                }
            };
            if changed {
                schedule_refresh(weak.clone(), state.clone(), false);
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    });
}

fn alive(pid: u64) -> bool {
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid as u32);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == 259; // STILL_ACTIVE
        windows_sys::Win32::Foundation::CloseHandle(h);
        ok
    }
}

fn read(f: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(f) else { return Vec::new() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    // Claude Code's own record of a running session.
    if let Some(pid) = v["pid"].as_u64() {
        let bridged = v["bridgeSessionId"].as_str().is_some_and(|b| !b.is_empty());
        return match v["sessionId"].as_str() {
            Some(id) if bridged && alive(pid) => vec![id.to_string()],
            _ => Vec::new(),
        };
    }
    if v["remoteControlUserEnabled"].as_bool() != Some(true) || v["isArchived"].as_bool() == Some(true) {
        return Vec::new();
    }
    ["cliSessionId", "lastAssistantCliSessionId"]
        .iter()
        .filter_map(|k| v[*k].as_str().map(String::from))
        .collect()
}

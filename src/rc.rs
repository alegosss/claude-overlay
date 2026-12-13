//! Which sessions have Remote Control turned on, from two places:
//! - Claude Code itself: %USERPROFILE%\.claude\sessions\<pid>.json for each
//!   running session, with `bridgeSessionId` while Remote Control is connected
//!   (VS Code, desktop app and terminal alike);
//! - the Claude desktop app: one file per session under
//!   %APPDATA%\Claude\claude-code-sessions with `remoteControlUserEnabled`.
//!
//! The same files carry each session's title as the app shows it
//! (`name` in Claude Code's record, `title` in the desktop app's).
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
        // file -> (modified, what it says)
        let mut cache: HashMap<PathBuf, (SystemTime, Info)> = HashMap::new();
        loop {
            let mut files = Vec::new();
            walk(&root, &mut files, 3);
            if let Ok(rd) = std::fs::read_dir(&live) {
                files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")));
            }
            let day_ago = SystemTime::now() - Duration::from_secs(24 * 3600);
            let mut on: HashSet<String> = HashSet::new();
            let mut titles: HashMap<String, String> = HashMap::new();
            let mut own_titles: Vec<(String, String)> = Vec::new();
            let mut cwds: HashMap<String, String> = HashMap::new();
            // Forget files that are gone.
            cache.retain(|f, _| files.contains(f));
            for f in files {
                let Ok(m) = std::fs::metadata(&f).and_then(|m| m.modified()) else { continue };
                if m < day_ago {
                    continue; // old sessions are not running
                }
                // A record of a running process is read again once it ends:
                // a killed session leaves its file as it was.
                let info = match cache.get(&f) {
                    Some((t, info)) if *t == m && info.pid.is_none_or(alive) => info.clone(),
                    _ => {
                        let info = read(&f);
                        cache.insert(f.clone(), (m, info.clone()));
                        info
                    }
                };
                on.extend(info.rc);
                cwds.extend(info.cwd);
                match info.title {
                    Some((id, t)) if info.own => own_titles.push((id, t)),
                    Some((id, t)) => {
                        titles.insert(id, t);
                    }
                    None => {}
                }
            }
            // Claude Code's own record wins (it has a rename made in the CLI too).
            titles.extend(own_titles);
            let changed = {
                let mut st = state.lock().unwrap();
                let mut changed = st.rc_ids != on || st.titles != titles;
                // The desktop app starts a session in a spare folder and then
                // moves it; the hook events keep the first folder. Claude
                // Code's record has the real one.
                for s in st.sessions.iter_mut() {
                    if let Some(c) = cwds.get(&s.id).filter(|c| **c != s.cwd) {
                        s.cwd = c.clone();
                        s.name = crate::model::project_name(c);
                        changed = true;
                    }
                }
                st.rc_ids = on;
                st.titles = titles;
                st.cwds = cwds;
                changed
            };
            if changed {
                schedule_refresh(weak.clone(), state.clone());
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

#[derive(Clone, Default)]
struct Info {
    /// Session ids with Remote Control on.
    rc: Vec<String>,
    /// (session id, title)
    title: Option<(String, String)>,
    /// From Claude Code's own record (not the desktop app's).
    own: bool,
    /// (session id, folder): Claude Code's record of where the session works.
    cwd: Option<(String, String)>,
    /// The process of Claude Code's own record, while it was running.
    pid: Option<u64>,
}

fn read(f: &Path) -> Info {
    let Ok(text) = std::fs::read_to_string(f) else { return Info::default() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Info::default() };
    let title = |id: Option<&str>, key: &str| {
        let t = v[key].as_str().map(str::trim).filter(|t| !t.is_empty())?;
        Some((id?.to_string(), t.to_string()))
    };
    // Claude Code's own record of a running session.
    if let Some(pid) = v["pid"].as_u64() {
        let bridged = v["bridgeSessionId"].as_str().is_some_and(|b| !b.is_empty());
        let id = v["sessionId"].as_str();
        let live = alive(pid);
        return Info {
            rc: match id {
                Some(id) if bridged && live => vec![id.to_string()],
                _ => Vec::new(),
            },
            title: if live { title(id, "name") } else { None },
            own: true,
            cwd: if live { title(id, "cwd") } else { None },
            pid: live.then_some(pid),
        };
    }
    if v["isArchived"].as_bool() == Some(true) {
        return Info::default();
    }
    Info {
        rc: if v["remoteControlUserEnabled"].as_bool() == Some(true) {
            ["cliSessionId", "lastAssistantCliSessionId"].iter().filter_map(|k| v[*k].as_str().map(String::from)).collect()
        } else {
            Vec::new()
        },
        title: title(v["cliSessionId"].as_str(), "title"),
        own: false,
        cwd: None,
        pid: None,
    }
}

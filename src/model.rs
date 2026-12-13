//! Overlay state: sessions, pending questions / permission requests, limits
//! and settings. Hook events from Claude Code are applied here.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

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
}

impl Default for Settings {
    fn default() -> Self {
        Settings { lang: 1, theme: 0, corner: 1, answer: true, wait: 1, sound: true, expanded: true, click_through: false, opacity_pct: 100, blur: false,
            notify_ask: true, notify_done: true, limit_warn: true, limit_eta: true,
            show_duration: true, show_title: false, stuck: 2, free_move: false, pos: None, pos_bottom: false,
            hotkey: 1, hide_fullscreen: 1, compact: 1, order: 0, done_keep: 2, width: 1, zoom: 0, weekly: 1, auto_collapse: 0, filter: 0, next_steps: true, anim_fps: 0,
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

/// Something worth a glow (and a sound) around the overlay.
#[derive(Clone, Copy, PartialEq)]
pub enum Notice {
    Ask,
    Done,
    Limit,
}

/// Limit warning shown as a banner until clicked away.
#[derive(Clone, Copy)]
pub struct Alert {
    pub weekly: bool,
    pub pct: f64,
    pub at: Instant,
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
    fn save(&self) {
        if let Ok(t) = serde_json::to_string(self) {
            write_whole(&data_dir().join("limits.json"), t);
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Activity {
    Ready,
    Thinking,
    Text(String),
    Tool { tool: String, arg: String, desc: String },
    Question(String),
    Permission(String),
    Done(String),
    Error(String),
    /// The turn ended but background work (a shell command, a subagent) is
    /// still running and will wake the session: (what, how many).
    Background(String, usize),
    /// Nothing running now, but a scheduled wake-up (/loop, cron) is set.
    Scheduled,
}

pub const RUNNING: i32 = 0;
pub const WAITING: i32 = 1;
pub const DONE: i32 = 2;
pub const ERROR: i32 = 3;

pub struct Session {
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub entry: String,
    pub status: i32,
    pub activity: Activity,
    pub updated: Instant,
    /// A message came in over Remote Control.
    pub remote: bool,
    /// When the current piece of work started (prompt sent).
    pub busy_since: Option<Instant>,
    /// Claude's last reply, a few lines of it (preview on hover, question context).
    pub last_msg: String,
    /// The task list the session keeps for the current turn, if any.
    pub plan: Option<Plan>,
}

pub const TASK_PENDING: i32 = 0;
pub const TASK_ACTIVE: i32 = 1;
pub const TASK_DONE: i32 = 2;
/// Deleted (TaskUpdate): kept so later task ids still point at the right item.
const TASK_GONE: i32 = -1;

/// A session's task list, rebuilt from the tools Claude uses to keep it:
/// the desktop app's `update_plan`, and `TodoWrite` / `TaskCreate` /
/// `TaskUpdate` in the CLI and VS Code.
#[derive(Clone, Default)]
pub struct Plan {
    pub intro: String,
    pub items: Vec<(String, i32)>,
}

impl Plan {
    pub fn visible(&self) -> impl Iterator<Item = &(String, i32)> {
        self.items.iter().filter(|(_, s)| *s != TASK_GONE)
    }
    pub fn total(&self) -> usize {
        self.visible().count()
    }
    pub fn done(&self) -> usize {
        self.visible().filter(|(_, s)| *s == TASK_DONE).count()
    }
    pub fn current(&self) -> Option<&str> {
        self.visible().find(|(_, s)| *s == TASK_ACTIVE).map(|(t, _)| t.as_str())
    }
    /// The turn ended normally: the step still running is done.
    fn finish(&mut self) {
        for it in &mut self.items {
            if it.1 == TASK_ACTIVE {
                it.1 = TASK_DONE;
            }
        }
    }
}

/// The Stop event's background tasks that are real work the session waits
/// for. An "MCP task" is a standing watch (live updates for an artifact and
/// the like) that can run for hours: the turn itself is over. Tasks that have
/// already ended can still be listed until the session hears of them.
fn background_work(p: &Value) -> Vec<Value> {
    let ended = |t: &Value| {
        matches!(
            t["status"].as_str().unwrap_or("").to_ascii_lowercase().as_str(),
            "completed" | "complete" | "done" | "finished" | "failed" | "error" | "killed" | "stopped" | "cancelled" | "canceled"
        )
    };
    p["background_tasks"]
        .as_array()
        .map(|a| a.iter().filter(|t| t["type"].as_str() != Some("MCP task") && !ended(t)).cloned().collect())
        .unwrap_or_default()
}

fn task_state(s: &str) -> i32 {
    match s {
        "completed" | "done" => TASK_DONE,
        "in_progress" => TASK_ACTIVE,
        "deleted" => TASK_GONE,
        _ => TASK_PENDING,
    }
}

/// Applies one task-list tool call to the session's plan. Other tools: no change.
fn apply_plan_tool(plan: &mut Option<Plan>, tool: &str, input: &Value) {
    let text = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    if tool.ends_with("__update_plan") {
        if let Some(items) = input["items"].as_array() {
            let intro = input["intro"].as_str().map(|s| s.trim().to_string());
            let old_intro = plan.as_ref().map(|p| p.intro.clone()).unwrap_or_default();
            *plan = Some(Plan {
                intro: intro.unwrap_or(old_intro),
                items: items.iter().map(|x| (text(&x["content"]), task_state(x["status"].as_str().unwrap_or("")))).collect(),
            });
        }
        let Some(p) = plan.as_mut() else { return };
        let n = p.items.len();
        if input["advance"].as_bool() == Some(true) {
            let cur = p.items.iter().position(|(_, s)| *s == TASK_ACTIVE);
            if let Some(c) = cur {
                p.items[c].1 = TASK_DONE;
            }
            let from = cur.map(|c| c + 1).unwrap_or(0);
            if let Some(next) = (from..n).chain(0..from).find(|&k| p.items[k].1 == TASK_PENDING) {
                p.items[next].1 = TASK_ACTIVE;
            }
        }
        for d in input["done"].as_array().into_iter().flatten() {
            if let Some(k) = d.as_u64().map(|k| k as usize).filter(|&k| k >= 1 && k <= n) {
                p.items[k - 1].1 = TASK_DONE;
            }
        }
        if let Some(k) = input["start"].as_u64().map(|k| k as usize).filter(|&k| k >= 1 && k <= n) {
            p.items[k - 1].1 = TASK_ACTIVE;
        }
    } else if tool == "TodoWrite" {
        if let Some(todos) = input["todos"].as_array() {
            *plan = Some(Plan {
                intro: String::new(),
                items: todos.iter().map(|t| (text(&t["content"]), task_state(t["status"].as_str().unwrap_or("")))).collect(),
            });
        }
    } else if tool == "TaskCreate" {
        let subject = text(&input["subject"]);
        if !subject.is_empty() {
            plan.get_or_insert_with(Plan::default).items.push((subject, TASK_PENDING));
        }
    } else if tool == "TaskUpdate" {
        // Task ids count from 1 in the order the tasks were created.
        let id = input["taskId"].as_str().and_then(|s| s.parse::<usize>().ok()).or(input["taskId"].as_u64().map(|v| v as usize));
        if let (Some(p), Some(k)) = (plan.as_mut(), id)
            && let Some(it) = p.items.get_mut(k.wrapping_sub(1))
        {
            if let Some(st) = input["status"].as_str() {
                it.1 = task_state(st);
            }
            let subj = text(&input["subject"]);
            if !subj.is_empty() {
                it.0 = subj;
            }
        }
    }
}

pub struct Question {
    pub header: String,
    pub question: String,
    pub options: Vec<(String, String)>,
    pub multi: bool,
}

pub enum PendingKind {
    Questions {
        questions: Vec<Question>,
        idx: usize,
        selected: Vec<Vec<bool>>,
        other: Vec<String>,
        other_sel: Vec<bool>,
    },
    Permission {
        tool: String,
        detail: String,
        desc: String,
        always: Option<String>,
    },
}

pub struct Pending {
    pub id: u64,
    /// An end-of-turn suggestion (the answer goes back through the Stop hook).
    pub next: bool,
    /// What led to the question (Claude's reply before it), shown above it.
    pub context: String,
    /// Put aside ("Open session"): still waiting, not shown until picked
    /// again from the session list.
    pub parked: bool,
    pub session_id: String,
    pub last_poll: Instant,
    pub answer: Option<Value>,
    pub kind: PendingKind,
}

pub struct State {
    pub sessions: Vec<Session>,
    pub pending: VecDeque<Pending>,
    pub next_id: u64,
    pub limits: Limits,
    pub settings: Settings,
    pub in_settings: bool,
    /// The session whose task list is open (clicked in the list).
    pub plan_open: Option<String>,
    /// Session ids in the order last drawn, for clicks.
    pub shown: Vec<String>,
    /// Notifications not yet shown (drained by the UI thread).
    pub notices: Vec<Notice>,
    pub alert: Option<Alert>,
    /// Recent 5-hour usage samples (unix time, percent), for the estimate.
    pub samples: VecDeque<(i64, f64)>,
    /// Hidden with the shortcut.
    pub user_hidden: bool,
    /// A full-screen game / video is in front.
    pub fs_busy: bool,
    pub autostart: bool,
    /// Sessions pinned to the top (right click).
    pub pinned: Vec<String>,
    /// The suggestion each session showed at the end of its turn, until it stops:
    /// session id -> (question, options).
    pub next_steps: std::collections::HashMap<String, (String, Vec<(String, String)>)>,
    /// Session ids with Remote Control on (from the desktop app's files).
    pub rc_ids: std::collections::HashSet<String>,
    /// Session titles as the app shows them (session id -> title).
    pub titles: std::collections::HashMap<String, String>,
    /// Each running session's folder from Claude Code's own record (session id -> cwd).
    pub cwds: std::collections::HashMap<String, String>,
}

impl State {
    pub fn new() -> Self {
        State {
            sessions: Vec::new(),
            pending: VecDeque::new(),
            next_id: 1,
            limits: Limits::load(),
            settings: Settings::load(),
            in_settings: false,
            plan_open: None,
            shown: Vec::new(),
            notices: Vec::new(),
            alert: None,
            samples: VecDeque::new(),
            user_hidden: false,
            fs_busy: false,
            autostart: false,
            pinned: Vec::new(),
            next_steps: std::collections::HashMap::new(),
            rc_ids: std::collections::HashSet::new(),
            titles: std::collections::HashMap::new(),
            cwds: std::collections::HashMap::new(),
        }
    }

    pub fn open_pending(&self) -> Option<&Pending> {
        self.pending.iter().find(|p| p.answer.is_none() && !p.parked)
    }
    pub fn open_pending_mut(&mut self) -> Option<&mut Pending> {
        self.pending.iter_mut().find(|p| p.answer.is_none() && !p.parked)
    }
    /// "Open session": set the shown question aside (it keeps waiting).
    /// Returns its session id.
    pub fn park(&mut self) -> Option<String> {
        let p = self.open_pending_mut()?;
        p.parked = true;
        Some(p.session_id.clone())
    }
    /// Whether the overlay should be on screen now.
    pub fn visible(&self) -> bool {
        if self.user_hidden {
            return false;
        }
        match self.settings.hide_fullscreen {
            _ if !self.fs_busy => true,
            1 => self.open_pending().is_some(),
            2 => false,
            _ => true,
        }
    }

    pub fn open_count(&self) -> usize {
        self.pending.iter().filter(|p| p.answer.is_none() && !p.parked).count()
    }

    /// Pins a session to the top of the list, or unpins it.
    pub fn toggle_pin(&mut self, id: String) {
        if let Some(p) = self.pinned.iter().position(|x| *x == id) {
            self.pinned.remove(p);
        } else {
            self.pinned.push(id);
        }
    }

    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    fn upsert(&mut self, id: &str, cwd: &str, entry: &str) -> &mut Session {
        // Claude Code's own record of the folder wins over the event's (see rc.rs).
        let cwd = self.cwds.get(id).map(String::as_str).unwrap_or(cwd);
        if let Some(i) = self.sessions.iter().position(|s| s.id == id) {
            let s = &mut self.sessions[i];
            if !cwd.is_empty() && s.cwd.is_empty() {
                s.cwd = cwd.to_string();
                s.name = project_name(cwd);
            }
            s.updated = Instant::now();
            return s;
        }
        self.sessions.push(Session {
            id: id.to_string(),
            name: project_name(cwd),
            cwd: cwd.to_string(),
            entry: entry_label(entry).to_string(),
            status: DONE,
            activity: Activity::Ready,
            updated: Instant::now(),
            remote: false,
            busy_since: None,
            last_msg: String::new(),
            plan: None,
        });
        self.sessions.last_mut().unwrap()
    }

    /// Drops what is stale: questions whose hook stopped polling (the user
    /// pressed Esc, or the session closed) and long-finished sessions.
    /// Returns true if anything changed.
    pub fn prune(&mut self) -> bool {
        let before = (self.pending.len(), self.sessions.len());
        self.pending.retain(|p| p.last_poll.elapsed().as_secs() < 6);
        let keep = self.settings.done_keep_secs();
        let pinned = &self.pinned;
        self.sessions.retain(|s| {
            let age = s.updated.elapsed().as_secs();
            match s.status {
                _ if pinned.contains(&s.id) => age < 12 * 3600,
                DONE => age < keep,
                ERROR => age < keep.max(3600),
                _ => age < 12 * 3600,
            }
        });
        self.pinned.retain(|id| self.sessions.iter().any(|s| &s.id == id));
        before != (self.pending.len(), self.sessions.len())
    }

    pub fn mark_remote(&mut self, entry: &str, p: &Value) {
        let sid = p["session_id"].as_str().unwrap_or("");
        if sid.is_empty() {
            return;
        }
        let cwd = p["cwd"].as_str().unwrap_or("");
        self.upsert(sid, cwd, entry).remote = true;
    }

    pub fn apply_statusline(&mut self, payload: &Value) {
        let rl = &payload["rate_limits"];
        let win = |v: &Value| -> Option<Window> {
            Some(Window { pct: v["used_percentage"].as_f64()?, resets_at: v["resets_at"].as_i64().unwrap_or(0) })
        };
        // Every open session reports the figures it last saw; an idle one can
        // report an older, lower one. Within one window usage only grows, so
        // a lower figure for the same window (same reset time, give or take a
        // minute or two) is stale: keep the newer one.
        let fresh = |new: Option<Window>, old: Option<Window>| -> Option<Window> {
            match (new, old) {
                (Some(n), Some(o)) if (n.resets_at - o.resets_at).abs() <= 120 && n.pct < o.pct => None,
                (n, _) => n,
            }
        };
        let five = fresh(win(&rl["five_hour"]), self.limits.five);
        let seven = fresh(win(&rl["seven_day"]), self.limits.seven);
        if five.is_some() || seven.is_some() {
            if five.is_some() {
                self.limits.five = five;
            }
            if seven.is_some() {
                self.limits.seven = seven;
            }
            let now = now_unix();
            self.limits.updated = Some(now);
            if let Some(w) = five {
                // A new window, or usage went down: the old samples say nothing.
                if self.samples.back().is_some_and(|&(_, p)| w.pct < p) {
                    self.samples.clear();
                }
                self.samples.push_back((now, w.pct));
                while self.samples.front().is_some_and(|&(t, _)| now - t > 3600) || self.samples.len() > 240 {
                    self.samples.pop_front();
                }
            }
            for (i, w) in [self.limits.five, self.limits.seven].into_iter().enumerate() {
                let Some(w) = w else { continue };
                let level = if w.pct >= 90.0 { 90 } else if w.pct >= 80.0 { 80 } else { 0 };
                let slot = &mut self.limits.warned[i];
                if slot.0 != w.resets_at {
                    *slot = (w.resets_at, 0);
                }
                if level > slot.1 {
                    slot.1 = level;
                    if self.settings.limit_warn {
                        self.notices.push(Notice::Limit);
                        self.alert = Some(Alert { weekly: i == 1, pct: w.pct, at: Instant::now() });
                    }
                }
            }
            self.limits.save();
        }
    }

    /// Seconds until the 5-hour limit is used up at the recent pace, if
    /// that happens before it resets.
    pub fn eta_five(&self) -> Option<i64> {
        let w = self.limits.five?;
        let now = now_unix();
        let recent: Vec<&(i64, f64)> = self.samples.iter().filter(|(t, _)| now - t <= 45 * 60).collect();
        let (&&(t0, p0), &&(t1, p1)) = (recent.first()?, recent.last()?);
        if t1 - t0 < 240 || p1 <= p0 {
            return None;
        }
        let rate = (p1 - p0) / (t1 - t0) as f64; // percent per second
        let secs = ((100.0 - w.pct) / rate) as i64 - (now - t1);
        let secs = secs.max(60);
        if w.resets_at > 0 && now + secs >= w.resets_at {
            return None;
        }
        Some(secs)
    }

    /// Applies one hook event. Returns the new pending id when the event
    /// opened a question or permission request the overlay should answer.
    pub fn apply_event(&mut self, entry: &str, p: &Value, wants_answer: bool) -> Option<u64> {
        let sid = p["session_id"].as_str().unwrap_or("");
        if sid.is_empty() {
            return None;
        }
        let event = p["hook_event_name"].as_str().unwrap_or("");
        if event == "SessionEnd" {
            self.sessions.retain(|s| s.id != sid);
            self.pending.retain(|x| x.session_id != sid);
            return None;
        }
        let cwd = p["cwd"].as_str().unwrap_or("");
        let tool = p["tool_name"].as_str().unwrap_or("").to_string();
        let input = &p["tool_input"];
        let background = background_work(p);
        // Claude's end-of-turn suggestion (desktop app): remember it; it is
        // asked in the overlay when the turn stops.
        if event == "PreToolUse" && tool == "mcp__ccd_turn__wrap_up" {
            match wrap_up(input) {
                Some(n) => self.next_steps.insert(sid.to_string(), n),
                None => self.next_steps.remove(sid),
            };
        }
        if event == "UserPromptSubmit" {
            self.next_steps.remove(sid);
        }
        let next_step = if event == "Stop" && wants_answer && self.settings.next_steps {
            self.next_steps.remove(sid)
        } else {
            None
        };
        let last_reply = p["last_assistant_message"].as_str().map(|m| clean_reply(m, 700));
        let lang = self.settings.lang;
        let s = self.upsert(sid, cwd, entry);
        let prev = s.status;
        if let Some(m) = last_reply.clone().filter(|m| !m.is_empty()) {
            s.last_msg = m;
        }
        let mut context = s.last_msg.clone();
        if event == "PreToolUse" && tool == "AskUserQuestion" {
            // What Claude wrote just before asking, from the transcript.
            context = p["transcript_path"].as_str().map(last_text_in_transcript).unwrap_or_default();
        }
        let mut new_pending: Option<PendingKind> = None;
        match event {
            "PreToolUse" => apply_plan_tool(&mut s.plan, &tool, input),
            // A new prompt starts a new list (the old one was for the last turn).
            "UserPromptSubmit" => s.plan = None,
            "Stop" if background.is_empty() => {
                if let Some(pl) = s.plan.as_mut() {
                    pl.finish();
                }
            }
            _ => {}
        }

        match event {
            "SessionStart" => {
                if s.status != RUNNING && s.status != WAITING {
                    s.status = DONE;
                    s.activity = Activity::Ready;
                }
            }
            "UserPromptSubmit" => {
                s.status = RUNNING;
                s.activity = Activity::Thinking;
                s.busy_since = Some(Instant::now());
            }
            "PreToolUse" if tool == "AskUserQuestion" => {
                let qs = parse_questions(input);
                s.status = WAITING;
                s.activity = Activity::Question(qs.first().map(|q| q.question.clone()).unwrap_or_default());
                if wants_answer && !qs.is_empty() {
                    let n = qs.len();
                    new_pending = Some(PendingKind::Questions {
                        selected: qs.iter().map(|q| vec![false; q.options.len()]).collect(),
                        questions: qs,
                        idx: 0,
                        other: vec![String::new(); n],
                        other_sel: vec![false; n],
                    });
                }
            }
            "PreToolUse" => {
                s.status = RUNNING;
                s.activity = tool_activity(&tool, input);
            }
            "PermissionRequest" => {
                let (detail, desc) = permission_detail(&tool, input);
                s.status = WAITING;
                s.activity = Activity::Permission(short(&format!("{tool} {detail}"), 80));
                if wants_answer {
                    new_pending = Some(PendingKind::Permission {
                        always: always_label(&p["permission_suggestions"]),
                        tool,
                        detail,
                        desc,
                    });
                }
            }
            "PostToolUse" | "PostToolUseFailure" => {
                s.status = RUNNING;
                if matches!(s.activity, Activity::Question(_) | Activity::Permission(_)) {
                    s.activity = Activity::Thinking;
                }
            }
            "Notification" => {
                let kind = p["notification_type"].as_str().unwrap_or("");
                let msg = p["message"].as_str().unwrap_or("").to_string();
                match kind {
                    "permission_prompt" | "elicitation_dialog" | "agent_needs_input" => {
                        s.status = WAITING;
                        if !matches!(s.activity, Activity::Permission(_) | Activity::Question(_)) && !msg.is_empty() {
                            s.activity = Activity::Text(msg);
                        }
                    }
                    "idle_prompt" if s.status != ERROR => s.status = DONE,
                    _ => {}
                }
            }
            "Stop" if next_step.is_some() => {
                let (ask, options) = next_step.clone().unwrap();
                s.status = WAITING;
                s.activity = Activity::Question(ask.clone());
                new_pending = Some(PendingKind::Questions {
                    selected: vec![vec![false; options.len()]],
                    questions: vec![Question {
                        header: if lang == 0 { "SLJEDEĆI KORAK".into() } else { "NEXT STEP".into() },
                        question: ask,
                        options,
                        multi: false,
                    }],
                    idx: 0,
                    other: vec![String::new()],
                    other_sel: vec![false],
                });
            }
            "Stop" if !background.is_empty() => {
                // Not done: it waits for its own background work, which will
                // wake it again.
                let t = &background[0];
                let what = [&t["description"], &t["command"]]
                    .iter()
                    .filter_map(|v| v.as_str())
                    .find(|v| !v.trim().is_empty())
                    .unwrap_or("")
                    .to_string();
                s.status = RUNNING;
                s.activity = Activity::Background(short(&what, 80), background.len());
            }
            "Stop" => {
                s.status = DONE;
                let last = p["last_assistant_message"].as_str().unwrap_or("");
                s.activity = Activity::Done(first_line(last, 90));
                if p["session_crons"].as_array().is_some_and(|a| !a.is_empty()) {
                    s.activity = Activity::Scheduled;
                }
            }
            "StopFailure" => {
                s.status = ERROR;
                let code = p["error"].as_str().unwrap_or("");
                let details = p["error_details"].as_str().unwrap_or("");
                s.activity = Activity::Error(if code.is_empty() { first_line(details, 80) } else { code.to_string() });
            }
            _ => {}
        }

        if s.status == RUNNING && s.busy_since.is_none() {
            s.busy_since = Some(Instant::now());
        }
        if matches!(s.status, DONE | ERROR) {
            s.busy_since = None;
        }
        let now_status = s.status;
        if now_status != prev {
            if now_status == WAITING && self.settings.notify_ask {
                self.notices.push(Notice::Ask);
            }
            if matches!(now_status, DONE | ERROR) && matches!(prev, RUNNING | WAITING) && self.settings.notify_done {
                self.notices.push(Notice::Done);
            }
        }

        if matches!(event, "Stop" | "StopFailure") {
            self.pending.retain(|x| x.session_id != sid || x.answer.is_some());
        }

        new_pending.map(|kind| {
            let id = self.next_id;
            self.next_id += 1;
            let next = event == "Stop";
            self.pending.push_back(Pending { id, next, context, parked: false, session_id: sid.to_string(), last_poll: Instant::now(), answer: None, kind });
            id
        })
    }

    /// Brings a session's waiting question to the front, so the overlay shows
    /// it now. Returns false if the session has none waiting here.
    pub fn focus_pending(&mut self, sid: &str) -> bool {
        let Some(i) = self.pending.iter().position(|p| p.session_id == sid && p.answer.is_none()) else { return false };
        let mut p = self.pending.remove(i).unwrap();
        p.parked = false;
        self.pending.push_front(p);
        true
    }

    pub fn has_pending(&self, sid: &str) -> bool {
        self.pending.iter().any(|p| p.session_id == sid && p.answer.is_none())
    }

    /// The hook polls for its answer. Some(answer) once given, None while
    /// waiting, Err(()) when the request is gone.
    pub fn poll(&mut self, id: u64) -> Result<Option<Value>, ()> {
        let Some(i) = self.pending.iter().position(|p| p.id == id) else { return Err(()) };
        self.pending[i].last_poll = Instant::now();
        if self.pending[i].answer.is_some() {
            let p = self.pending.remove(i).unwrap();
            return Ok(p.answer);
        }
        Ok(None)
    }

    pub fn cancel(&mut self, id: u64) {
        self.pending.retain(|p| p.id != id);
    }

    /// Option `i` of the open question; `i == options.len()` is "Other".
    pub fn pick_option(&mut self, i: usize) {
        let Some(p) = self.open_pending_mut() else { return };
        let PendingKind::Questions { questions, idx, selected, other_sel, .. } = &mut p.kind else { return };
        let q = &questions[*idx];
        if i < q.options.len() {
            if q.multi {
                selected[*idx][i] = !selected[*idx][i];
            } else {
                selected[*idx].iter_mut().for_each(|x| *x = false);
                selected[*idx][i] = true;
                other_sel[*idx] = false;
            }
        } else if i == q.options.len() {
            if !q.multi {
                selected[*idx].iter_mut().for_each(|x| *x = false);
            }
            other_sel[*idx] = if q.multi { !other_sel[*idx] } else { true };
        }
    }

    /// Focus on the "Other" field selects it.
    pub fn pick_other(&mut self) {
        let Some(p) = self.open_pending_mut() else { return };
        let PendingKind::Questions { questions, idx, selected, other_sel, .. } = &mut p.kind else { return };
        if !questions[*idx].multi {
            selected[*idx].iter_mut().for_each(|x| *x = false);
        }
        other_sel[*idx] = true;
    }

    /// Text typed under "Other". Returns true if the selection changed.
    pub fn set_other(&mut self, text: &str) -> bool {
        let Some(p) = self.open_pending_mut() else { return false };
        let PendingKind::Questions { questions, idx, selected, other, other_sel } = &mut p.kind else { return false };
        other[*idx] = text.to_string();
        if other_sel[*idx] {
            return false;
        }
        if !questions[*idx].multi {
            selected[*idx].iter_mut().for_each(|x| *x = false);
        }
        other_sel[*idx] = true;
        true
    }

    /// "Next" / "Send": moves to the next question or completes the answer.
    pub fn send_question(&mut self) {
        let Some(p) = self.open_pending_mut() else { return };
        let PendingKind::Questions { questions, idx, selected, other, other_sel } = &mut p.kind else { return };
        let has = selected[*idx].iter().any(|x| *x) || (other_sel[*idx] && !other[*idx].trim().is_empty());
        if !has {
            return;
        }
        if *idx + 1 < questions.len() {
            *idx += 1;
        } else if let Some(a) = build_answers(&p.kind) {
            p.answer = Some(a);
            let sid = p.session_id.clone();
            self.mark_running(&sid);
        }
    }

    /// After an answer the session carries on: show it as working at once.
    fn mark_running(&mut self, sid: &str) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
            if s.busy_since.is_none() {
                s.busy_since = Some(Instant::now());
            }
            s.status = RUNNING;
            s.activity = Activity::Thinking;
            s.updated = Instant::now();
        }
    }

    /// Allow / deny / always allow the open permission request.
    pub fn answer_permission(&mut self, value: Value) {
        if let Some(p) = self.open_pending_mut()
            && matches!(p.kind, PendingKind::Permission { .. })
        {
            p.answer = Some(value);
            let sid = p.session_id.clone();
            self.mark_running(&sid);
        }
    }

    /// "Open session": hand the open request back to Claude's own dialog.
    /// Returns the session id.
    pub fn hand_back(&mut self) -> Option<String> {
        let p = self.open_pending_mut()?;
        p.answer = Some(json!({ "open_app": true }));
        Some(p.session_id.clone())
    }
}

/// The desktop app's end-of-turn suggestion (`wrap_up`): (question, buttons),
/// or None when it has no question or no buttons.
fn wrap_up(input: &Value) -> Option<(String, Vec<(String, String)>)> {
    let ask = input["ask"].as_str().unwrap_or("").trim().to_string();
    let opts: Vec<(String, String)> = input["actions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let label = x["label"].as_str().filter(|l| !l.is_empty()).or(x["action"].as_str())?;
                    Some((action_label(label), String::new()))
                })
                .collect()
        })
        .unwrap_or_default();
    (!ask.is_empty() && !opts.is_empty()).then_some((ask, opts))
}

/// Button text for the desktop app's own actions ("commit", "create_pr", ...).
fn action_label(a: &str) -> String {
    match a {
        "commit" => "Commit".into(),
        "create_pr" => "Create PR".into(),
        "merge" => "Merge".into(),
        "verify" => "Verify".into(),
        "fix_ci" => "Fix CI".into(),
        "address_comments" => "Address comments".into(),
        "resolve_conflicts" => "Resolve conflicts".into(),
        "archive" => "Archive".into(),
        "new_session" => "New session".into(),
        l => l.to_string(),
    }
}

pub fn project_name(cwd: &str) -> String {
    let t = cwd.trim_end_matches(['\\', '/']);
    let n = t.rsplit(['\\', '/']).next().unwrap_or(t);
    if n.is_empty() { "Claude".into() } else { n.to_string() }
}

pub fn entry_label(entry: &str) -> &'static str {
    let e = entry.to_ascii_lowercase();
    if e.contains("vscode") {
        "VS Code"
    } else if e.contains("desktop") {
        "Desktop"
    } else if e.contains("jetbrains") {
        "JetBrains"
    } else if e.starts_with("sdk") && !e.ends_with("cli") {
        "SDK"
    } else {
        "CLI"
    }
}

pub fn short(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The newest text Claude wrote in this turn, read from the end of the
/// session's transcript (JSON lines), cleaned like a reply.
fn last_text_in_transcript(path: &str) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(400_000);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = Vec::new();
    if f.read_to_end(&mut buf).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&buf);
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        // Stop at the user's own prompt: older text belongs to another turn.
        if v["type"] == "user" && v["message"]["content"].is_string() {
            break;
        }
        if v["type"] != "assistant" {
            continue;
        }
        if let Some(parts) = v["message"]["content"].as_array() {
            let t: Vec<&str> = parts.iter().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect();
            if !t.is_empty() {
                return clean_reply(&t.join("\n"), 700);
            }
        }
    }
    String::new()
}

/// Claude's reply as plain text: no code blocks or markdown marks, list
/// items as "•", at most `max` characters.
pub fn clean_reply(s: &str, max: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_code = false;
    for line in s.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || t.is_empty() || t.starts_with('|') {
            continue;
        }
        let mut l = t.trim_start_matches('#').trim().replace("**", "").replace('`', "");
        if let Some(rest) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            l = format!("• {rest}");
        }
        out.push(l);
    }
    short(&out.join("\n"), max)
}

fn first_line(s: &str, max: usize) -> String {
    // Prefer the first line of prose over a markdown heading.
    let clean = |l: &str| l.trim().trim_start_matches(['#', '*', '-', '>', ' ']).trim().to_string();
    let lines: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    let line = lines
        .iter()
        .find(|l| !l.trim_start().starts_with('#'))
        .or(lines.first())
        .map(|l| clean(l))
        .unwrap_or_default();
    short(&line.replace("**", "").replace('`', ""), max)
}

fn tool_activity(tool: &str, input: &Value) -> Activity {
    let st = |k: &str| input[k].as_str().unwrap_or("").to_string();
    let (arg, desc) = match tool {
        "Bash" | "PowerShell" => (short(&st("command"), 70), short(&st("description"), 90)),
        "Edit" | "MultiEdit" | "Write" | "Read" => (project_name(&st("file_path")), String::new()),
        "NotebookEdit" => (project_name(&st("notebook_path")), String::new()),
        "Grep" | "Glob" => (short(&st("pattern"), 50), String::new()),
        "WebFetch" => (short(&st("url"), 60), String::new()),
        "WebSearch" => (short(&st("query"), 60), String::new()),
        "Task" | "Agent" => (short(&st("description"), 70), String::new()),
        "Skill" => (st("skill"), String::new()),
        "TodoWrite" => {
            let active = input["todos"]
                .as_array()
                .and_then(|a| a.iter().find(|t| t["status"] == "in_progress"))
                .and_then(|t| t["activeForm"].as_str().or(t["content"].as_str()))
                .unwrap_or("");
            (short(active, 90), String::new())
        }
        _ => (String::new(), String::new()),
    };
    Activity::Tool { tool: tool.to_string(), arg, desc }
}

fn parse_questions(input: &Value) -> Vec<Question> {
    input["questions"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|q| Question {
                    header: q["header"].as_str().unwrap_or("").to_string(),
                    question: q["question"].as_str().unwrap_or("").to_string(),
                    multi: q["multiSelect"].as_bool().unwrap_or(false),
                    options: q["options"]
                        .as_array()
                        .map(|o| {
                            o.iter()
                                .map(|x| {
                                    (
                                        x["label"].as_str().unwrap_or("").to_string(),
                                        x["description"].as_str().unwrap_or("").to_string(),
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn permission_detail(tool: &str, input: &Value) -> (String, String) {
    let st = |k: &str| input[k].as_str().unwrap_or("").to_string();
    match tool {
        "Bash" | "PowerShell" => (short(&st("command"), 400), short(&st("description"), 200)),
        "Edit" | "MultiEdit" | "Write" | "Read" => (st("file_path"), String::new()),
        "NotebookEdit" => (st("notebook_path"), String::new()),
        "WebFetch" => (st("url"), short(&st("prompt"), 160)),
        "WebSearch" => (st("query"), String::new()),
        "ExitPlanMode" => (short(&st("plan"), 300), String::new()),
        _ => {
            let t = serde_json::to_string(input).unwrap_or_default();
            (short(&t, 300), String::new())
        }
    }
}

/// Text for the "always allow" button, from Claude Code's own suggestion.
fn always_label(sugg: &Value) -> Option<String> {
    let first = sugg.as_array()?.first()?;
    if first["type"] == "addRules" {
        let r = first["rules"].as_array()?.first()?;
        let name = r["toolName"].as_str().unwrap_or("");
        let content = r["ruleContent"].as_str().unwrap_or("");
        return Some(if content.is_empty() { name.to_string() } else { short(&format!("{name}({content})"), 48) });
    }
    if first["type"] == "setMode" {
        return Some(first["mode"].as_str().unwrap_or("").to_string());
    }
    Some(String::new())
}

/// The answer for a question set, once each question has an answer.
pub fn build_answers(kind: &PendingKind) -> Option<Value> {
    let PendingKind::Questions { questions, selected, other, other_sel, .. } = kind else { return None };
    let mut map = serde_json::Map::new();
    for (i, q) in questions.iter().enumerate() {
        let mut parts: Vec<String> = q
            .options
            .iter()
            .zip(&selected[i])
            .filter(|(_, s)| **s)
            .map(|((l, _), _)| l.clone())
            .collect();
        if other_sel[i] && !other[i].trim().is_empty() {
            parts.push(other[i].trim().to_string());
        }
        if parts.is_empty() {
            return None;
        }
        map.insert(q.question.clone(), Value::String(parts.join(", ")));
    }
    Some(json!({ "answers": map }))
}

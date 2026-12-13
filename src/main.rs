#![windows_subsystem = "windows"]
//! Claude overlay: a small always-on-top window that shows every Claude Code
//! session, answers its questions and permission requests, and shows the
//! 5-hour and weekly limits.

mod i18n;
mod model;
mod rc;
mod server;
mod settings;
mod setup;
mod setup_ui;
mod tray;
mod win;

use model::{PendingKind, State};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

slint::include_modules!();

pub type Shared = Arc<Mutex<State>>;

fn main() {
    if setup_first() {
        return;
    }
    win::set_zoom_env(settings::Settings::load().zoom_factor());
    // After a restart (new size), wait for the old copy to let go.
    let restarted = std::env::args().any(|a| a == "--restart");
    let mut ok = win::single_instance();
    for _ in 0..30 {
        if ok || !restarted {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        ok = win::single_instance();
    }
    if !ok {
        return;
    }
    let state: Shared = Arc::new(Mutex::new(State::new()));
    state.lock().unwrap().autostart = win::autostart_on();
    let app = AppWindow::new().expect("window");

    app.set_version(env!("CARGO_PKG_VERSION").into());
    app.set_flag_en(flag(include_bytes!("../ui/img/en.rgba")));
    app.set_flag_hr(flag(include_bytes!("../ui/img/hr.rgba")));
    wire_callbacks(&app, &state);
    server::start(state.clone(), app.as_weak());
    rc::start(state.clone(), app.as_weak());
    tray::start(state.clone(), app.as_weak());
    {
        let weak = app.as_weak();
        let st = state.clone();
        let key = st.lock().unwrap().settings.hotkey;
        win::hotkey_thread(key, move || {
            let st = st.clone();
            let _ = weak.upgrade_in_event_loop(move |app| on_hotkey(&app, &st));
        });
    }

    refresh(&app, &state);
    app.show().expect("show");
    // The native window exists once the event loop runs: style it then.
    {
        let weak = app.as_weak();
        let st = state.clone();
        slint::Timer::single_shot(Duration::from_millis(60), move || {
            if let Some(app) = weak.upgrade() {
                win::style_window(&app);
                win::no_border(&app);
                app.set_max_h(win::work_height(&app));
                let s = st.lock().unwrap().settings.clone();
                let free = if s.free_move { s.pos.map(|(x, y)| (x, y, s.pos_bottom)) } else { None };
                win::place(&app, s.corner, free);
                refresh(&app, &st);
            }
        });
    }

    // Light housekeeping every second: stale requests, full-screen apps, a
    // position the user dragged to; times and durations every 10 s.
    let timer = slint::Timer::default();
    {
        let weak = app.as_weak();
        let st = state.clone();
        let mut ticks = 0u32;
        let mut mouse_seen = std::time::Instant::now();
        timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
            ticks += 1;
            let mut changed = st.lock().unwrap().prune();
            {
                let mut s = st.lock().unwrap();
                let busy = s.settings.hide_fullscreen != 0 && win::fullscreen_busy();
                if busy != s.fs_busy {
                    s.fs_busy = busy;
                    changed = true;
                }
                if s.settings.free_move
                    && let Some(app) = weak.upgrade()
                {
                    let (x, y, b) = win::current_anchor(&app);
                    if s.settings.pos != Some((x, y)) || s.settings.pos_bottom != b {
                        s.settings.pos = Some((x, y));
                        s.settings.pos_bottom = b;
                        s.settings.save();
                    }
                }
            }
            // Collapse the expanded view once the mouse has been away a while.
            if let Some(app) = weak.upgrade() {
                let mut s = st.lock().unwrap();
                let idle = s.settings.collapse_secs();
                if win::cursor_inside(&app) || idle.is_none() || !s.settings.expanded {
                    mouse_seen = std::time::Instant::now();
                } else if idle.is_some_and(|t| mouse_seen.elapsed().as_secs() >= t)
                    && !s.in_settings
                    && s.open_pending().is_none()
                {
                    s.settings.expanded = false;
                    s.plan_open = None;
                    s.settings.save();
                    changed = true;
                }
                drop(s);
            }
            // In a limit's last minute the reset time counts down in seconds.
            let near_reset = {
                let s = st.lock().unwrap();
                let now = model::now_unix();
                [s.limits.five, s.limits.seven].iter().flatten().any(|w| (0..=61).contains(&(w.resets_at - now)))
            };
            if (changed || near_reset || ticks.is_multiple_of(10))
                && let Some(app) = weak.upgrade()
            {
                refresh(&app, &st);
            }
        });
    }

    // While click-through is on, holding Ctrl makes the overlay clickable.
    let ctrl_timer = slint::Timer::default();
    {
        let weak = app.as_weak();
        let st = state.clone();
        let mut last = false;
        ctrl_timer.start(slint::TimerMode::Repeated, Duration::from_millis(120), move || {
            if !st.lock().unwrap().settings.click_through {
                return;
            }
            let held = win::ctrl_held();
            if held != last {
                last = held;
                if let Some(app) = weak.upgrade() {
                    refresh(&app, &st);
                }
            }
        });
    }

    slint::run_event_loop_until_quit().ok();
}

/// A language flag (Wikimedia Commons), stored as width, height, RGBA bytes.
/// Shows the setup window instead of the overlay when this exe isn't the
/// installed copy (first run of the download), or for --setup / --uninstall.
/// Returns true when this process should end afterwards.
fn setup_first() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    let start = if has("--uninstall") {
        setup_ui::Start::Uninstall
    } else if has("--setup") || (!cfg!(debug_assertions) && !setup::running_installed() && !has("--no-setup")) {
        setup_ui::Start::Welcome
    } else {
        return false;
    };
    win::set_zoom_env(1.0);
    match setup_ui::run(start) {
        setup_ui::After::OpenOverlay => setup::launch_installed(),
        setup_ui::After::DeleteInstallDir => setup::delete_dir_after_exit(),
        setup_ui::After::Nothing => {}
    }
    true
}

fn flag(raw: &[u8]) -> slint::Image {
    let (w, h) = (raw[0] as u32, raw[1] as u32);
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&raw[2..], w, h);
    slint::Image::from_rgba8(buf)
}

/// Called from the server thread after the state changed.
pub fn schedule_refresh(weak: slint::Weak<AppWindow>, state: Shared) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(app) = weak.upgrade() {
            notify(&app, &state);
            refresh(&app, &state);
        }
    });
}

/// Glow (and sound) for what happened since the last call.
fn notify(app: &AppWindow, state: &Shared) {
    let mut st = state.lock().unwrap();
    if st.notices.is_empty() {
        return;
    }
    let n: Vec<model::Notice> = std::mem::take(&mut st.notices);
    use model::Notice::*;
    // Three pulses for something new; one short pulse when an answered
    // request leaves the next one waiting.
    let (kind, pulses) = if n.contains(&Limit) {
        (3, 3)
    } else if n.contains(&Ask) {
        (1, 3)
    } else if n.contains(&Done) {
        (2, 3)
    } else {
        (1, 1)
    };
    if n.contains(&Ask) {
        st.user_hidden = false;
    }
    let sound = st.settings.sound && pulses == 3;
    drop(st);
    glow(app, kind, pulses);
    if sound {
        win::beep();
    }
}

thread_local! {
    static GLOW_END: slint::Timer = slint::Timer::default();
}

/// Starts the glow from the beginning, also when one is already running
/// (several notices at once still give one glow).
fn glow(app: &AppWindow, kind: i32, pulses: i32) {
    app.set_glowing(false);
    app.set_glow_kind(kind);
    app.set_glow_pulses(pulses);
    // Off for a frame, so the glow element is made again and starts over.
    let weak = app.as_weak();
    slint::Timer::single_shot(Duration::from_millis(30), move || {
        if let Some(app) = weak.upgrade() {
            app.set_glowing(true);
        }
    });
    let weak = app.as_weak();
    GLOW_END.with(|t| {
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(30 + 600 * pulses as u64 + 100), move || {
            if let Some(app) = weak.upgrade() {
                app.set_glowing(false);
            }
        })
    });
}

/// The global shortcut: show / hide, or focus a waiting question.
pub(crate) fn on_hotkey(app: &AppWindow, state: &Shared) {
    let (pending, hidden) = {
        let s = state.lock().unwrap();
        (s.open_pending().is_some(), s.user_hidden)
    };
    if hidden || pending {
        state.lock().unwrap().user_hidden = false;
        refresh(app, state);
        if pending {
            win::focus_self(app);
        }
    } else {
        state.lock().unwrap().user_hidden = true;
        refresh(app, state);
    }
}

fn place_now(app: &AppWindow, state: &Shared) {
    let s = state.lock().unwrap();
    let free = if s.settings.free_move { Some(win::current_anchor(app)) } else { None };
    let corner = s.settings.corner;
    drop(s);
    win::place(app, corner, free);
}

fn place_soon(app: &AppWindow, state: &Shared) {
    let weak = app.as_weak();
    let st = state.clone();
    slint::Timer::single_shot(Duration::from_millis(30), move || {
        if let Some(app) = weak.upgrade() {
            place_now(&app, &st);
        }
    });
}

fn ring(lang: u8, w: Option<settings::Window>, weekly: bool, eta: Option<i64>) -> RingData {
    let label: SharedString = i18n::limit_label(lang, weekly).into();
    // `sub` is the reset time; the UI puts a circular-arrow icon before it.
    let now = model::now_unix();
    match w.filter(|w| w.resets_at == 0 || w.resets_at > now) {
        None => RingData {
            has: false,
            pct: "".into(),
            value: 0.0,
            level: 0,
            label,
            sub: i18n::no_data(lang).into(),
            eta: SharedString::new(),
        },
        Some(w) => {
            let pct = w.pct.clamp(0.0, 100.0);
            let (wd, h, m) = win::local_time(w.resets_at);
            let sub = if w.resets_at > 0 {
                i18n::reset_text(lang, w.resets_at - now, wd, h, m)
            } else {
                String::new()
            };
            RingData {
                has: true,
                pct: format!("{:.0}", pct).into(),
                value: pct as f32,
                level: if pct >= 85.0 { 2 } else if pct >= 60.0 { 1 } else { 0 },
                label,
                sub: sub.into(),
                eta: eta.map(|e| i18n::eta_text(lang, e)).unwrap_or_default().into(),
            }
        }
    }
}

/// Puts `rows` into a list in the UI. Reuses the list's model and changes only
/// the rows that differ, so items stay (and can slide) instead of being rebuilt;
/// a new model only when the number of rows changed.
fn fill<T: Clone + PartialEq + 'static>(cur: ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if let Some(m) = cur.as_any().downcast_ref::<VecModel<T>>()
        && m.row_count() == rows.len()
    {
        for (k, r) in rows.into_iter().enumerate() {
            if m.row_data(k).as_ref() != Some(&r) {
                m.set_row_data(k, r);
            }
        }
        return;
    }
    set(ModelRc::new(VecModel::from(rows)));
}

thread_local! {
    static DOT_CLOCK: slint::Timer = slint::Timer::default();
    static SPIN_CLOCK: slint::Timer = slint::Timer::default();
}

/// Runs an animation clock every `every` (None stops it), so the UI redraws at
/// that rate and only while something moves. `tick` gets the milliseconds since
/// the clock started.
fn run_clock(timer: &'static std::thread::LocalKey<slint::Timer>, app: &AppWindow, every: Option<Duration>, tick: fn(&AppWindow, i64)) {
    timer.with(|t| match every {
        Some(d) if !t.running() || t.interval() != d => {
            let weak = app.as_weak();
            let start = std::time::Instant::now();
            t.start(slint::TimerMode::Repeated, d, move || {
                if let Some(app) = weak.upgrade() {
                    tick(&app, start.elapsed().as_millis() as i64);
                }
            });
        }
        None if t.running() => t.stop(),
        _ => {}
    });
}

thread_local! {
    /// The language the UI strings were last set for.
    static TR_LANG: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
}

pub fn refresh(app: &AppWindow, state: &Shared) {
    let mut st = state.lock().unwrap();
    // The ~95 UI strings change only with the language.
    if TR_LANG.replace(Some(st.settings.lang)) != Some(st.settings.lang) {
        app.set_tr(i18n::tr(st.settings.lang));
    }
    show_settings(app, &st);
    show_limits(app, &mut st);
    let top_runs = show_sessions(app, &mut st);

    // Which view?
    let mut view = if st.settings.expanded { 1 } else { 0 };
    if let Some(v) = show_pending(app, &st) {
        view = v;
    } else if st.settings.expanded && show_plan(app, &st) {
        view = 5;
    }
    if st.in_settings {
        view = 4;
    }
    app.set_view(view);
    let visible = st.visible();
    // Pulsing dots: a working or waiting session's, and the one above a
    // question or permission. About 15 frames a second.
    let shown = visible && view != 4 && !st.settings.anim_off;
    let pulse = matches!(view, 2 | 3) || st.sessions.iter().any(|s| s.status <= model::WAITING);
    run_clock(&DOT_CLOCK, app, (shown && pulse).then_some(Duration::from_millis(66)), |a, ms| a.global::<Theme>().set_clock(ms));
    // The spinner (running step of an open task list, or of the collapsed
    // view's top session) at the chosen rate; at 60 it runs on animation-tick().
    let plan_spins = view == 5 && st.plan_open.as_ref().and_then(|id| st.session(id)).and_then(|s| s.plan.as_ref()).is_some_and(|p| p.current().is_some());
    let fps = st.settings.spin_fps();
    let spin_every = (shown && (plan_spins || (view == 0 && top_runs)) && fps < 60).then(|| Duration::from_millis(1000 / fps as u64));
    run_clock(&SPIN_CLOCK, app, spin_every, |a, ms| a.global::<Theme>().set_spin_clock(ms));
    let look = win::Look {
        // Any transparency brings the frosted-glass blur with it.
        blur: st.settings.opacity_pct < 100,
        dark: app.get_is_dark(),
        // Click-through only while nothing needs an answer and settings are closed.
        click_through: st.settings.click_through && view <= 1 && !win::ctrl_held(),
    };
    drop(st);
    win::apply_look(app, look);
    win::set_visible(app, visible);
}

/// The settings page and the look that follows the settings.
fn show_settings(app: &AppWindow, st: &State) {
    let lang = st.settings.lang;
    app.set_theme_mode(st.settings.theme as i32);
    app.set_s_lang(lang as i32);
    app.set_s_corner(st.settings.corner as i32);
    app.set_s_answer(st.settings.answer);
    app.set_s_wait(st.settings.wait as i32);
    app.set_s_sound(st.settings.sound);
    app.set_s_click(st.settings.click_through);
    app.set_s_opacity(st.settings.opacity_pct.clamp(30, 100) as i32);
    app.global::<Theme>().set_glass(st.settings.glass());
    // Any transparency brings the frosted-glass blur with it.
    app.global::<Theme>().set_frost(st.settings.opacity_pct < 100);
    app.set_s_free(st.settings.free_move);
    app.set_s_notify_ask(st.settings.notify_ask);
    app.set_s_notify_done(st.settings.notify_done);
    app.set_s_limit_warn(st.settings.limit_warn);
    app.set_s_limit_eta(st.settings.limit_eta);
    app.set_s_duration(st.settings.show_duration);
    app.set_s_title(st.settings.show_title);
    app.set_s_stuck(st.settings.stuck as i32);
    app.set_s_hotkey(st.settings.hotkey as i32);
    app.set_s_hide_fs(st.settings.hide_fullscreen as i32);
    app.set_s_autostart(st.autostart);
    app.set_s_compact(st.settings.compact as i32);
    app.set_s_order(st.settings.order as i32);
    app.set_s_done_keep(st.settings.done_keep as i32);
    app.set_s_width(st.settings.width as i32);
    app.set_s_zoom(st.settings.zoom as i32);
    app.set_s_weekly(st.settings.weekly as i32);
    app.set_s_auto_collapse(st.settings.auto_collapse as i32);
    app.set_s_filter(st.settings.filter as i32);
    app.set_s_next(st.settings.next_steps);
    app.set_s_anim_fps(st.settings.anim_fps as i32);
    app.set_s_anim_off(st.settings.anim_off);
    // No animations: 0 keeps the spinner on its clock, which then does not run.
    app.global::<Theme>().set_spin_fps(if st.settings.anim_off { 0 } else { st.settings.spin_fps() });
    app.global::<Theme>().set_anim_off(st.settings.anim_off);
    app.set_win_width(st.settings.width_px());
    // In a bottom corner the overlay grows upwards: the arrows follow.
    app.set_grows_up(if st.settings.free_move { st.settings.pos_bottom } else { st.settings.corner >= 2 });
    app.set_corner_label(i18n::corner_name(lang, st.settings.corner).into());

}

/// The limit rings, the warning banner and when they were last updated.
fn show_limits(app: &AppWindow, st: &mut State) {
    let lang = st.settings.lang;
    let eta = if st.settings.limit_eta { st.eta_five() } else { None };
    app.set_ring5(ring(lang, st.limits.five, false, eta));
    app.set_ring7(ring(lang, st.limits.seven, true, None));
    if st.alert.is_some_and(|a| a.at.elapsed().as_secs() > 15 * 60) {
        st.alert = None;
    }
    app.set_alert_text(match st.alert {
        Some(a) => i18n::alert_text(lang, a.weekly, a.pct, if a.weekly { None } else { eta }).into(),
        None => SharedString::new(),
    });
    app.set_alert_level(st.alert.map(|a| if a.pct >= 90.0 { 2 } else { 1 }).unwrap_or(0));
    let upd = st.limits.updated.map(|t| (model::now_unix() - t).max(0) as u64);
    app.set_updated(i18n::updated(lang, upd).into());
}

/// The session list, the collapsed view and the task list's header row.
/// Returns whether the collapsed view's top session is working through a task
/// list (its line then shows a spinner).
fn show_sessions(app: &AppWindow, st: &mut State) -> bool {
    let lang = st.settings.lang;
    // The list model keeps the sessions in the order they started, so a row
    // never changes which session it shows; each row's `slot` says where it
    // sits, and the UI slides it there. Pinned sessions come first; then, in
    // the "fixed" order, finished sessions slide to the bottom; in "by state"
    // order: waiting, working, errors, done. Start order within each group.
    let rank = |s: i32| match s {
        model::WAITING => 0,
        model::RUNNING => 1,
        model::ERROR => 2,
        _ => 3,
    };
    let want = match st.settings.filter {
        1 => "VS Code",
        2 => "Desktop",
        3 => "CLI",
        _ => "",
    };
    let vis: Vec<usize> = (0..st.sessions.len())
        .filter(|&i| want.is_empty() || st.sessions[i].entry == want)
        .collect();
    let by_state = st.settings.order == 1;
    let mut sorted = vis.clone();
    sorted.sort_by_key(|&i| {
        let s = &st.sessions[i];
        let group = if by_state { rank(s.status) } else { (s.status == model::DONE) as i32 };
        (!st.pinned.contains(&s.id), group)
    });
    let slot_of = |i: usize| sorted.iter().position(|&x| x == i).unwrap_or(0) as i32;
    // The collapsed view's "most important" session is chosen by state.
    let top_i = vis.iter().copied().min_by_key(|&i| (rank(st.sessions[i].status), !st.pinned.contains(&st.sessions[i].id)));
    let stuck_after = st.settings.stuck_secs();
    let show_dur = st.settings.show_duration;
    let make_row = |i: usize| {
        let s = &st.sessions[i];
        let quiet = s.updated.elapsed().as_secs();
        // Waiting for its own background work is not being stuck.
        let stuck = s.status == model::RUNNING
            && !matches!(s.activity, model::Activity::Background(..))
            && stuck_after.is_some_and(|t| quiet >= t);
        let dur = match s.busy_since {
            Some(b) if show_dur && s.status <= model::WAITING && b.elapsed().as_secs() >= 60 => i18n::duration(b.elapsed().as_secs()),
            _ => String::new(),
        };
        let title = st.titles.get(&s.id).filter(|t| st.settings.show_title && !t.trim().is_empty());
        SessionRow {
            name: title.unwrap_or(&s.name).clone().into(),
            src: s.entry.clone().into(),
            status: s.status,
            label: if stuck { i18n::stuck_label(lang).into() } else { i18n::status_label(lang, s.status).into() },
            line: if stuck {
                i18n::stuck_line(lang, quiet).into()
            } else if let Some(step) = s.plan.as_ref().and_then(|p| p.current()).filter(|_| s.status == model::RUNNING) {
                // Working through its task list: the step it is on says more than the tool.
                model::short(step, 120).into()
            } else {
                model::short(&i18n::activity(lang, &s.activity), 120).into()
            },
            ago: i18n::ago(lang, quiet).into(),
            remote: s.remote || st.rc_ids.contains(&s.id),
            dur: dur.into(),
            stuck,
            slot: slot_of(i),
            pinned: st.pinned.contains(&s.id),
            preview: if s.status == model::DONE { s.last_msg.clone().into() } else { SharedString::new() },
            can_answer: st.has_pending(&s.id),
            plan_done: s.plan.as_ref().map_or(0, |p| p.done() as i32),
            plan_total: s.plan.as_ref().map_or(0, |p| p.total() as i32),
        }
    };
    let rows: Vec<SessionRow> = vis.iter().map(|&i| make_row(i)).collect();
    if let Some(r) = st.plan_open.as_ref().and_then(|id| st.sessions.iter().position(|s| s.id == *id)).map(make_row) {
        app.set_plan_row(r);
    }
    app.set_has_top(top_i.is_some());
    if let Some(t) = top_i {
        app.set_top(make_row(t));
    }
    // Collapsed, "all active": one line per working / waiting session.
    let active: Vec<SessionRow> = sorted
        .iter()
        .filter(|&&i| st.sessions[i].status <= model::WAITING)
        .take(5)
        .map(|&i| make_row(i))
        .collect();
    let all = st.settings.compact == 1 && !active.is_empty();
    let listed = if all { active.len() } else { 1 };
    app.set_compact_all(all);
    app.set_more_text(if rows.len() > listed { format!("+{}", rows.len() - listed).into() } else { SharedString::new() });
    fill(app.get_active(), active, |m| app.set_active(m));
    fill(app.get_sessions(), rows, |m| app.set_sessions(m));
    st.shown = vis.iter().map(|&i| st.sessions[i].id.clone()).collect();
    !all && top_i.is_some_and(|i| st.sessions[i].status == model::RUNNING && st.sessions[i].plan.as_ref().is_some_and(|p| p.done() < p.total()))
}

/// The question or permission request waiting for an answer, if any: fills
/// its screen and returns its view (2 question, 3 permission).
fn show_pending(app: &AppWindow, st: &State) -> Option<i32> {
    let lang = st.settings.lang;
    let Some(p) = st.open_pending() else {
        app.set_queue_text(SharedString::new());
        return None;
    };
    let wait_min = st.settings.wait_secs().div_ceil(60);
    let sess = st.session(&p.session_id);
    let sname: SharedString = sess.map(|s| s.name.clone()).unwrap_or_default().into();
    let ssrc: SharedString = sess.map(|s| s.entry.clone()).unwrap_or_default().into();
    app.set_queue_text(i18n::queue_text(lang, st.open_count() - 1).into());
    match &p.kind {
        PendingKind::Questions { questions, idx, selected, other, other_sel } => {
            let q = &questions[*idx];
            app.set_q_session(sname);
            app.set_q_src(ssrc);
            app.set_q_header(i18n::question_header(lang, &q.header, *idx, questions.len()).into());
            app.set_q_text(q.question.clone().into());
            app.set_q_context(p.context.clone().into());
            app.set_q_multi(q.multi);
            app.set_q_last(*idx + 1 == questions.len());
            let opts: Vec<OptRow> = q
                .options
                .iter()
                .zip(&selected[*idx])
                .map(|((l, d), s)| OptRow { label: l.clone().into(), desc: d.clone().into(), selected: *s })
                .collect();
            fill(app.get_q_options(), opts, |m| app.set_q_options(m));
            app.set_q_other_selected(other_sel[*idx]);
            if app.get_q_other().as_str() != other[*idx] {
                app.set_q_other(other[*idx].clone().into());
            }
            app.set_q_hint(format!("{} · {}", i18n::question_hint(lang, q.options.len(), q.multi), i18n::handback_hint(lang, wait_min)).into());
            Some(2)
        }
        PendingKind::Permission { tool, detail, desc, always } => {
            app.set_p_session(sname);
            app.set_p_src(ssrc);
            app.set_p_tool(tool.to_uppercase().into());
            app.set_p_detail(detail.clone().into());
            app.set_p_desc(desc.clone().into());
            app.set_p_has_always(always.is_some());
            app.set_p_always_label(i18n::always_allow(lang, always.as_deref().unwrap_or("")).into());
            app.set_p_hint(i18n::handback_hint(lang, wait_min).into());
            Some(3)
        }
    }
}

/// The task list of the session clicked in the list. Returns false if there is none to show.
fn show_plan(app: &AppWindow, st: &State) -> bool {
    let Some(s) = st.plan_open.as_ref().and_then(|id| st.session(id)) else { return false };
    let Some(plan) = s.plan.as_ref() else { return false };
    app.set_plan_intro(plan.intro.clone().into());
    let items: Vec<PlanItem> = plan.visible().map(|(t, k)| PlanItem { text: t.clone().into(), state: *k }).collect();
    fill(app.get_plan_items(), items, |m| app.set_plan_items(m));
    app.set_pin_text(match (st.settings.lang, st.pinned.contains(&s.id)) {
        (0, false) => "Prikvači na vrh",
        (0, true) => "Otkvači",
        (_, false) => "Pin to top",
        (_, true) => "Unpin",
    }.into());
    true
}

/// Wraps a state change as a UI callback: run it, then redraw.
fn act<F: Fn(&mut State) + 'static>(app: &AppWindow, state: &Shared, f: F) -> impl Fn() + 'static {
    let weak = app.as_weak();
    let st = state.clone();
    move || {
        f(&mut st.lock().unwrap());
        if let Some(app) = weak.upgrade() {
            // An answer given here can leave the next request waiting: pulse once.
            notify(&app, &st);
            refresh(&app, &st);
        }
    }
}

/// Same, for callbacks with one argument.
fn act1<T, F: Fn(&mut State, T) + 'static>(app: &AppWindow, state: &Shared, f: F) -> impl Fn(T) + 'static {
    let weak = app.as_weak();
    let st = state.clone();
    move |v| {
        f(&mut st.lock().unwrap(), v);
        if let Some(app) = weak.upgrade() {
            notify(&app, &st);
            refresh(&app, &st);
        }
    }
}

/// Two arguments (a setting's name and value); also re-places the window,
/// since free placement may have changed.
fn act2<A, B, F: Fn(&mut State, A, B) + 'static>(app: &AppWindow, state: &Shared, f: F) -> impl Fn(A, B) + 'static {
    let weak = app.as_weak();
    let st = state.clone();
    move |a, b| {
        f(&mut st.lock().unwrap(), a, b);
        if let Some(app) = weak.upgrade() {
            refresh(&app, &st);
            place_soon(&app, &st);
        }
    }
}

fn wire_callbacks(app: &AppWindow, state: &Shared) {
    app.on_expand(act(app, state, |s| {
        s.settings.expanded = true;
        s.settings.save();
    }));
    app.on_collapse(act(app, state, |s| {
        s.settings.expanded = false;
        s.plan_open = None;
        s.settings.save();
    }));
    app.on_open_settings(act(app, state, |s| s.in_settings = true));
    app.on_close_settings(act(app, state, |s| s.in_settings = false));
    app.on_quit(|| {
        tray::remove();
        let _ = slint::quit_event_loop();
    });
    // Its own process: the setup window may stop or replace this one.
    app.on_open_setup(|| {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--setup").env_remove("SLINT_SCALE_FACTOR").spawn();
        }
    });
    app.on_size_changed({
        let weak = app.as_weak();
        let st = state.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                place_now(&app, &st);
            }
        }
    });
    app.on_drag({
        let weak = app.as_weak();
        let st = state.clone();
        move || {
            if st.lock().unwrap().settings.free_move
                && let Some(app) = weak.upgrade()
            {
                win::drag(&app);
            }
        }
    });
    app.on_dismiss_alert(act(app, state, |s| s.alert = None));
    app.on_set_bool(act2(app, state, |s, name: SharedString, v: bool| {
        let st = &mut s.settings;
        match name.as_str() {
            "free" => {
                st.free_move = v;
                st.pos = None;
            }
            "notify-ask" => st.notify_ask = v,
            "notify-done" => st.notify_done = v,
            "limit-warn" => st.limit_warn = v,
            "limit-eta" => st.limit_eta = v,
            "duration" => st.show_duration = v,
            "title" => st.show_title = v,
            "next-steps" => st.next_steps = v,
            "anim-off" => st.anim_off = v,
            "autostart" => {
                win::set_autostart(v);
                s.autostart = win::autostart_on();
                return;
            }
            _ => return,
        }
        st.save();
    }));
    app.on_set_int(act2(app, state, |s, name: SharedString, v: i32| {
        let st = &mut s.settings;
        match name.as_str() {
            "stuck" => st.stuck = v.clamp(0, 3) as u8,
            "hotkey" => {
                st.hotkey = v.clamp(0, 2) as u8;
                win::set_hotkey(st.hotkey);
            }
            "hide-fs" => st.hide_fullscreen = v.clamp(0, 2) as u8,
            "compact" => st.compact = v.clamp(0, 1) as u8,
            "order" => st.order = v.clamp(0, 1) as u8,
            "done-keep" => st.done_keep = v.clamp(0, 3) as u8,
            "width" => st.width = v.clamp(0, 2) as u8,
            "zoom" => {
                if st.zoom != v.clamp(0, 2) as u8 {
                    st.zoom = v.clamp(0, 2) as u8;
                    st.save();
                    win::restart();
                }
                return;
            }
            "weekly" => st.weekly = v.clamp(0, 2) as u8,
            "auto-collapse" => st.auto_collapse = v.clamp(0, 3) as u8,
            "filter" => st.filter = v.clamp(0, 3) as u8,
            "anim-fps" => st.anim_fps = v.clamp(0, 2) as u8,
            _ => return,
        }
        st.save();
    }));

    app.on_set_lang(act1(app, state, |s, i: i32| {
        s.settings.lang = i.clamp(0, 1) as u8;
        s.settings.save();
    }));
    app.on_set_theme(act1(app, state, |s, i: i32| {
        s.settings.theme = i.clamp(0, 2) as u8;
        s.settings.save();
    }));
    app.on_set_answer(act1(app, state, |s, b: bool| {
        s.settings.answer = b;
        s.settings.save();
    }));
    app.on_set_wait(act1(app, state, |s, i: i32| {
        s.settings.wait = i.clamp(0, 2) as u8;
        s.settings.save();
    }));
    app.on_set_sound(act1(app, state, |s, b: bool| {
        s.settings.sound = b;
        s.settings.save();
    }));
    app.on_set_click(act1(app, state, |s, b: bool| {
        s.settings.click_through = b;
        s.settings.save();
    }));
    app.on_set_opacity(act1(app, state, |s, i: i32| {
        s.settings.opacity_pct = i.clamp(30, 100) as u8;
        s.settings.save();
    }));
    {
        let weak = app.as_weak();
        let st = state.clone();
        app.on_set_corner(move |i| {
            {
                let mut s = st.lock().unwrap();
                s.settings.corner = i.clamp(0, 3) as u8;
                // Picking a corner ends free placement.
                s.settings.free_move = false;
                s.settings.pos = None;
                s.settings.save();
            }
            if let Some(app) = weak.upgrade() {
                refresh(&app, &st);
                place_soon(&app, &st);
            }
        });
    }

    // Right click pins a session to the top (or unpins it).
    app.on_pin_clicked(act1(app, state, |s, i: i32| {
        if let Some(id) = s.shown.get(i as usize).cloned() {
            s.toggle_pin(id);
        }
    }));

    // Clicking a session brings its app to the front.
    {
        let st = state.clone();
        let weak = app.as_weak();
        app.on_session_clicked(move |i| {
            let mut s = st.lock().unwrap();
            let Some(id) = s.shown.get(i as usize).cloned() else { return };
            // A question waiting here: show it in the overlay. Otherwise
            // bring the session's app to the front.
            if s.focus_pending(&id) {
                s.in_settings = false;
                drop(s);
                if let Some(app) = weak.upgrade() {
                    refresh(&app, &st);
                }
            } else if s.session(&id).is_some_and(|x| x.plan.is_some()) {
                // It keeps a task list: show it (the app opens from there).
                s.plan_open = Some(id);
                drop(s);
                if let Some(app) = weak.upgrade() {
                    refresh(&app, &st);
                }
            } else if let Some(sess) = s.session(&id) {
                win::focus_app(&sess.entry, &sess.cwd);
            }
        });
    }

    // Task list screen
    app.on_close_plan(act(app, state, |s| s.plan_open = None));
    app.on_plan_open_session(act(app, state, |s| {
        if let Some(sess) = s.plan_open.as_ref().and_then(|id| s.session(id)) {
            win::focus_app(&sess.entry, &sess.cwd);
        }
    }));
    app.on_plan_pin(act(app, state, |s| {
        if let Some(id) = s.plan_open.clone() {
            s.toggle_pin(id);
        }
    }));

    // Questions
    app.on_pick_option(act1(app, state, |s, i: i32| s.pick_option(i.max(0) as usize)));
    app.on_pick_other(act(app, state, |s| s.pick_other()));
    {
        let weak = app.as_weak();
        let st = state.clone();
        app.on_other_edited(move |text| {
            // The box is multi-line so long answers wrap; Enter still sends.
            if text.contains(['\n', '\r']) {
                let clean: String = text.chars().filter(|c| *c != '\n' && *c != '\r').collect();
                let mut s = st.lock().unwrap();
                s.set_other(&clean);
                s.send_question();
                drop(s);
                if let Some(app) = weak.upgrade() {
                    app.set_q_other(clean.into());
                    notify(&app, &st);
                    refresh(&app, &st);
                }
                return;
            }
            let changed = st.lock().unwrap().set_other(&text);
            if changed && let Some(app) = weak.upgrade() {
                refresh(&app, &st);
            }
        });
    }
    app.on_send_question(act(app, state, |s| s.send_question()));
    // "Open session": bring the app up, keep the question waiting here.
    app.on_open_session(act(app, state, |s| {
        if let Some(sess) = s.park().and_then(|id| s.session(&id)) {
            win::focus_app(&sess.entry, &sess.cwd);
        }
    }));
    // "Answer in Claude": hand the question back to Claude's own dialog.
    app.on_hand_back(act(app, state, |s| {
        if let Some(sess) = s.hand_back().and_then(|id| s.session(&id)) {
            win::focus_app(&sess.entry, &sess.cwd);
        }
    }));

    // Permissions
    app.on_allow(act(app, state, |s| s.answer_permission(serde_json::json!({ "behavior": "allow" }))));
    app.on_allow_always(act(app, state, |s| {
        s.answer_permission(serde_json::json!({ "behavior": "allow", "always": true }))
    }));
    app.on_deny(act(app, state, |s| s.answer_permission(serde_json::json!({ "behavior": "deny" }))));
}

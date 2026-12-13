//! Croatian and English text. Language 0 = Hrvatski, 1 = English.

use crate::Tr;

pub fn tr(lang: u8) -> Tr {
    let hr = lang == 0;
    let s = |h: &str, e: &str| -> slint::SharedString { if hr { h.into() } else { e.into() } };
    Tr {
        title: s("Claude Sesije", "Claude Sessions"),
        settings: s("Postavke", "Settings"),
        waiting_answer: s("Čeka tvoj odgovor", "Waiting for you"),
        needs_permission: s("Traži dopuštenje", "Needs permission"),
        other: s("Drugo", "Other"),
        other_placeholder: s("Upiši svoj odgovor…", "Type your own answer…"),
        send: s("Pošalji odgovor", "Send answer"),
        next: s("Dalje", "Next"),
        open_session: s("Otvori sesiju", "Open session"),
        allow: s("Dopusti", "Allow"),
        deny: s("Odbij", "Deny"),
        may_run: s("Smije li Claude ovo napraviti?", "Let Claude do this?"),
        corner: s("Kut", "Corner"),
        language: s("Jezik", "Language"),
        theme: s("Tema", "Theme"),
        theme_system: s("Sustav", "System"),
        theme_dark: s("Tamna", "Dark"),
        theme_light: s("Svijetla", "Light"),
        light_hint: s("Overlay je dizajniran prvenstveno za tamnu temu; svijetla je osnovna varijanta.", "The overlay is designed mainly for dark mode; light is a basic variant."),
        answer_here: s("Odgovaranje na pitanja i dopuštenja iz overlaya", "Answer questions and permissions in the overlay"),
        wait: s("Koliko čekati prije vraćanja pitanja u Claude", "How long to wait before handing back to Claude"),
        sound: s("Zvuk kad Claude nešto pita", "Sound when Claude asks"),
        off: s("Isključeno", "Off"),
        quit: s("Zatvori overlay", "Quit overlay"),
        setup: s("Postavljanje i uklanjanje", "Setup and uninstall"),
        no_sessions: s("Nema aktivnih sesija", "No active sessions"),
        min2: s("2 min", "2 min"),
        min5: s("5 min", "5 min"),
        min10: s("10 min", "10 min"),
        click_through: s("Klikanje kroz overlay", "Click-through"),
        click_hint: s("Drži Ctrl kad ipak želiš kliknuti", "Hold Ctrl when you do want to click"),
        opacity: s("Neprozirnost", "Opacity"),
        opacity_hint: s("Ispod 100 % pozadina iza se zamućuje", "Below 100 % what's behind is blurred"),
        g_look: s("Izgled", "Appearance"),
        g_place: s("Položaj", "Position"),
        g_questions: s("Pitanja i dopuštenja", "Questions and permissions"),
        g_notify: s("Obavijesti", "Notifications"),
        g_sessions: s("Sesije", "Sessions"),
        g_system: s("Sustav", "System"),
        g_perf: s("Performanse", "Performance"),
        g_updates: s("Ažuriranja", "Updates"),
        upd_check: s("Provjeravaj nove verzije", "Check for updates"),
        upd_check_hint: s("Jednom dnevno, s GitHuba. Ne šalje ništa o tebi.", "Once a day, from GitHub. Sends nothing about you."),
        upd_auto: s("Instaliraj ažuriranja automatski", "Install updates automatically"),
        upd_auto_hint: s("Kad nijedna sesija ne radi niti čeka tebe.", "When no session is working or waiting for you."),
        upd_check_now: s("Provjeri sada", "Check now"),
        upd_whats_new: s("Što je novo", "What's new"),
        upd_now: s("Ažuriraj sada", "Update now"),
        upd_notes: s("Bilješke", "Release notes"),
        upd_cancel: s("Odustani", "Cancel"),
        upd_retry: s("Pokušaj ponovno", "Try again"),
        upd_page: s("Stranica za preuzimanje", "Download page"),
        upd_update: s("Ažuriraj", "Update"),
        wn_title: s("Što je novo", "What's new"),
        wn_ok: s("U redu", "Got it"),
        wn_all: s("Sve bilješke", "All release notes"),
        anim_off: s("Bez animacija", "No animations"),
        anim_off_hint: s("Vrtnja, pulsiranje točkica i prijelazi stoje. Najmanja potrošnja procesora; obavijest rubom ostaje.", "Spinners, pulsing dots and transitions stand still. Least CPU; the notification glow stays."),
        free_move: s("Slobodno pomicanje", "Move freely"),
        free_hint: s("Povuci overlay za gornju traku ili za kružić", "Drag the overlay by its top bar or the ring"),
        notify_ask: s("Kad Claude nešto pita", "When Claude asks something"),
        notify_done: s("Kad sesija završi ili javi grešku", "When a session finishes or fails"),
        notify_hint: s("Overlay zasvijetli; zvuk ako je uključen", "The overlay glows; plus a sound if it's on"),
        limit_warn: s("Upozorenje kad limit prijeđe 80 % i 90 %", "Warn when a limit passes 80 % and 90 %"),
        limit_eta: s("Procjena kad će se 5-satni limit potrošiti", "Estimate when the 5-hour limit runs out"),
        show_duration: s("Prikaži koliko dugo sesija radi", "Show how long a session has been working"),
        show_title: s("Naslov sesije umjesto imena mape", "Session title instead of the folder name"),
        show_title_hint: s("Naslov iz Claude aplikacije; bez njega ime mape", "The title from the Claude app; the folder name if it has none"),
        stuck: s("Upozori ako sesija ništa ne javlja", "Warn when a session goes quiet"),
        min20: s("20 min", "20 min"),
        autostart: s("Pokreni s Windowsom", "Start with Windows"),
        hotkey: s("Prečac za prikaži / sakrij", "Show / hide shortcut"),
        hotkey_hint: s("Kad čeka pitanje, prečac ga otvara pa odmah biraš tipkama 1–4", "When a question waits, the shortcut focuses it so you can press 1–4"),
        hide_fs: s("Kod igre ili videa preko cijelog ekrana", "During full-screen games or video"),
        hide_off: s("Ne skrivaj", "Keep shown"),
        hide_q: s("Pokaži pitanja", "Show questions"),
        hide_all: s("Sakrij sve", "Hide all"),
        compact_view: s("Smanjeni prikaz pokazuje", "Collapsed view shows"),
        compact_top: s("Najvažniju sesiju", "Most important"),
        compact_all: s("Sve koje rade", "All active"),
        compact_more: s("ostalih", "more"),
        order: s("Redoslijed sesija", "Session order"),
        order_fixed: s("Stalan", "Fixed"),
        order_state: s("Po stanju", "By state"),
        order_hint: s("Stalan: redom kako su pokrenute, ništa ne skače", "Fixed: in the order they started, nothing jumps"),
        done_keep: s("Ukloni gotove sesije nakon", "Remove finished sessions after"),
        h3: s("3 h", "3 h"),
        pin_hint: s("Desni klik na sesiju je prikvači na vrh", "Right-click a session to pin it on top"),
        filter: s("Prikaži sesije iz", "Show sessions from"),
        all: s("Svih", "All"),
        width: s("Širina", "Width"),
        narrow: s("Uska", "Narrow"),
        normal: s("Normalna", "Normal"),
        wide: s("Široka", "Wide"),
        zoom: s("Veličina teksta i elemenata", "Text and element size"),
        weekly: s("Tjedni limit", "Weekly limit"),
        weekly_hide: s("Sakrij", "Hide"),
        weekly_exp: s("U proširenom", "Expanded"),
        weekly_all: s("Svugdje", "Everywhere"),
        auto_collapse: s("Automatski smanji kad miš ode", "Collapse when the mouse leaves"),
        s30: s("30 s", "30 s"),
        min1: s("1 min", "1 min"),
        next_steps: s("I Claudeovi prijedlozi na kraju odgovora", "Claude's end-of-turn suggestions too"),
        anim_fps: s("FPS animacija", "Animation FPS"),
        anim_fps_hint: s("Mijenja FPS nekih animacija (vrtnja koraka koji je u tijeku). Manje troši manje procesora.", "Frame rate of some animations (the spinning step in progress). Lower uses less CPU."),
        next_hint: s("Pitanje kojim Claude završi odgovor (s gumbima u desktop aplikaciji ili samo kao zadnji red); dok čeka tvoj odgovor, sesija stoji", "The question Claude ends a reply with (buttons in the desktop app, or just its last line); the session waits for your answer meanwhile"),
        context: s("Claude je napisao", "Claude wrote"),
        answer_btn: s("Odgovori", "Answer"),
        hand_back: s("Odgovori u Claudeu", "Answer in Claude"),
    }
}

pub fn corner_name(lang: u8, c: u8) -> &'static str {
    match (lang, c) {
        (0, 0) => "Gore lijevo",
        (0, 1) => "Gore desno",
        (0, 2) => "Dolje lijevo",
        (0, _) => "Dolje desno",
        (_, 0) => "Top left",
        (_, 1) => "Top right",
        (_, 2) => "Bottom left",
        _ => "Bottom right",
    }
}

pub fn status_label(lang: u8, status: i32) -> &'static str {
    match (lang, status) {
        (0, 0) => "Radi",
        (0, 1) => "Čeka",
        (0, 2) => "Gotovo",
        (0, _) => "Greška",
        (_, 0) => "Working",
        (_, 1) => "Waiting",
        (_, 2) => "Done",
        _ => "Error",
    }
}

pub fn ago(lang: u8, secs: u64) -> String {
    if secs < 60 {
        if lang == 0 { "sada".into() } else { "now".into() }
    } else if secs < 3600 {
        format!("{} min", secs / 60)
    } else {
        format!("{} h", secs / 3600)
    }
}

pub fn updated(lang: u8, secs: Option<u64>) -> String {
    match secs {
        None => if lang == 0 { "Još nema podataka o limitima (pokreni Claude Code sesiju)".into() } else { "No limit data yet (start a Claude Code session)".into() },
        Some(s) if s < 60 => if lang == 0 { "Ažurirano upravo sada".into() } else { "Updated just now".into() },
        Some(s) => {
            let a = ago(lang, s);
            if lang == 0 { format!("Ažurirano prije {a}") } else { format!("Updated {a} ago") }
        }
    }
}

/// "4 min", "1 h 5 min", "40 s".
pub fn duration(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s")
    } else if secs < 3600 {
        format!("{} min", secs / 60)
    } else if secs % 3600 < 60 {
        format!("{} h", secs / 3600)
    } else {
        format!("{} h {} min", secs / 3600, (secs % 3600) / 60)
    }
}

pub fn stuck_label(lang: u8) -> &'static str {
    if lang == 0 { "Zapela?" } else { "Stuck?" }
}

pub fn stuck_line(lang: u8, secs: u64) -> String {
    let d = duration(secs);
    if lang == 0 { format!("Ništa ne javlja već {d}. Možda čeka nešto u terminalu.") } else { format!("Silent for {d}. It may be waiting on something.") }
}

pub fn eta_text(lang: u8, secs: i64) -> String {
    let d = duration(secs.max(0) as u64);
    if lang == 0 { format!("pun za ~{d}") } else { format!("full in ~{d}") }
}

pub fn alert_text(lang: u8, weekly: bool, pct: f64, eta: Option<i64>) -> String {
    let p = pct.round() as i64;
    let mut t = match (lang, weekly) {
        (0, false) => format!("5-satni limit je na {p} %"),
        (0, true) => format!("Tjedni limit je na {p} %"),
        (_, false) => format!("5-hour limit is at {p} %"),
        _ => format!("Weekly limit is at {p} %"),
    };
    if let (false, Some(e)) = (weekly, eta) {
        let d = duration(e.max(0) as u64);
        t.push_str(&if lang == 0 { format!(" · pun za ~{d}") } else { format!(" · full in ~{d}") });
    }
    t
}

pub fn limit_label(lang: u8, weekly: bool) -> &'static str {
    match (lang, weekly) {
        (0, false) => "5-satni limit",
        (0, true) => "Tjedni limit",
        (_, false) => "5-hour limit",
        _ => "Weekly limit",
    }
}

pub fn no_data(lang: u8) -> &'static str {
    if lang == 0 { "nema podataka" } else { "no data" }
}

/// Reset time after the circular-arrow icon: "2h 13m" or "pon 09:00".
pub fn reset_text(lang: u8, secs_left: i64, weekday: u16, hour: u16, minute: u16) -> String {
    if secs_left <= 0 {
        return if lang == 0 { "sada".into() } else { "now".into() };
    }
    if secs_left < 60 {
        // The last minute in seconds, never "0 min".
        return format!("{secs_left} s");
    }
    if secs_left < 24 * 3600 {
        // Round up: "1 min" until it is really under a minute.
        let total = (secs_left + 59) / 60;
        let (h, m) = (total / 60, total % 60);
        if h > 0 { format!("{h}h {m}m") } else { format!("{m} min") }
    } else {
        let days_hr = ["ned", "pon", "uto", "sri", "čet", "pet", "sub"];
        let days_en = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let d = (weekday as usize).min(6);
        if lang == 0 {
            format!("{} {:02}:{:02}", days_hr[d], hour, minute)
        } else {
            format!("{} {:02}:{:02}", days_en[d], hour, minute)
        }
    }
}

pub fn question_header(lang: u8, header: &str, idx: usize, count: usize) -> String {
    let mut s = header.to_uppercase();
    if count > 1 {
        if !s.is_empty() {
            s.push_str(" · ");
        }
        if lang == 0 {
            s.push_str(&format!("PITANJE {} OD {}", idx + 1, count));
        } else {
            s.push_str(&format!("QUESTION {} OF {}", idx + 1, count));
        }
    }
    s
}

pub fn question_hint(lang: u8, n_opts: usize, multi: bool) -> String {
    let last = n_opts + 1;
    match (lang, multi) {
        (0, false) => format!("Enter šalje · 1–{last} bira opciju"),
        (0, true) => format!("Možeš odabrati više · 1–{last} uključuje opciju"),
        (_, false) => format!("Enter sends · 1–{last} picks an option"),
        _ => format!("Pick as many as you like · 1–{last} toggles"),
    }
}

pub fn handback_hint(lang: u8, minutes: u64) -> String {
    if lang == 0 {
        format!("Bez odgovora {minutes} min → vraća se u Claude")
    } else {
        format!("No answer in {minutes} min → back to Claude")
    }
}

pub fn queue_text(lang: u8, n: usize) -> String {
    if n == 0 {
        return String::new();
    }
    if lang == 0 {
        if n == 1 { "U redu čeka još 1 zahtjev".into() } else { format!("U redu čeka još {n} zahtjeva") }
    } else if n == 1 {
        "1 more request waiting".into()
    } else {
        format!("{n} more requests waiting")
    }
}

pub fn always_allow(lang: u8, what: &str) -> String {
    if what.is_empty() {
        return if lang == 0 { "Uvijek dopusti ovo".into() } else { "Always allow this".into() };
    }
    if lang == 0 { format!("Uvijek dopusti „{what}“") } else { format!("Always allow “{what}”") }
}

/// Activity line shown under a session's name.
pub fn activity(lang: u8, a: &crate::model::Activity) -> String {
    use crate::model::Activity::*;
    let hr = lang == 0;
    match a {
        Ready => if hr { "Spremna za rad".into() } else { "Ready".into() },
        Thinking => if hr { "Razmišlja…".into() } else { "Thinking…".into() },
        Text(t) => t.clone(),
        Question(q) => if hr { format!("Pita: {q}") } else { format!("Asks: {q}") },
        Permission(t) => if hr { format!("Traži dopuštenje: {t}") } else { format!("Needs permission: {t}") },
        Done(t) if !t.is_empty() => t.clone(),
        Done(_) => if hr { "Završila odgovor".into() } else { "Finished".into() },
        Error(t) => error_text(hr, t),
        Background(what, n) => {
            let more = if *n > 1 { format!(" (+{})", n - 1) } else { String::new() };
            match (hr, what.is_empty()) {
                (true, false) => format!("Čeka pozadinski zadatak: {what}{more}"),
                (true, true) => format!("Čeka pozadinski zadatak{more}"),
                (false, false) => format!("Waiting for background task: {what}{more}"),
                (false, true) => format!("Waiting for a background task{more}"),
            }
        }
        Scheduled => if hr { "Gotovo · zakazano je ponovno buđenje".into() } else { "Done · a wake-up is scheduled".into() },
        Tool { tool, arg, desc } => tool_line(hr, tool, arg, desc),
    }
}

fn error_text(hr: bool, code: &str) -> String {
    let pick = |h: &str, e: &str| if hr { h.to_string() } else { e.to_string() };
    match code {
        "rate_limit" => pick("Dosegnut limit potrošnje", "Usage limit reached"),
        "overloaded" | "server_error" => pick("Claude je trenutno preopterećen", "Claude is overloaded right now"),
        "authentication_failed" => pick("Prijava nije uspjela", "Sign-in failed"),
        "billing_error" => pick("Problem s naplatom", "Billing problem"),
        "invalid_request" => pick("Neispravan zahtjev", "Invalid request"),
        "max_output_tokens" => pick("Odgovor je predug", "Reply too long"),
        "" => pick("Nepoznata greška", "Unknown error"),
        t => if hr { format!("Greška: {t}") } else { format!("Error: {t}") },
    }
}

fn tool_line(hr: bool, tool: &str, arg: &str, desc: &str) -> String {
    let pick = |h: String, e: String| if hr { h } else { e };
    match tool {
        "Bash" | "PowerShell" => {
            if !desc.is_empty() {
                desc.to_string()
            } else {
                pick(format!("Pokreće: {arg}"), format!("Running: {arg}"))
            }
        }
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => pick(format!("Uređuje {arg}"), format!("Editing {arg}")),
        "Read" => pick(format!("Čita {arg}"), format!("Reading {arg}")),
        "Grep" | "Glob" => pick(format!("Pretražuje kod: {arg}"), format!("Searching code: {arg}")),
        "WebFetch" => pick(format!("Čita web stranicu {arg}"), format!("Reading web page {arg}")),
        "WebSearch" => pick(format!("Pretražuje web: {arg}"), format!("Searching the web: {arg}")),
        "Task" | "Agent" => pick(format!("Podagent: {arg}"), format!("Subagent: {arg}")),
        "TodoWrite" => {
            if !arg.is_empty() { arg.to_string() } else { pick("Ažurira popis zadataka".into(), "Updating the task list".into()) }
        }
        "Skill" => pick(format!("Koristi skill {arg}"), format!("Using skill {arg}")),
        t if t.starts_with("mcp__") => {
            let name = t.rsplit("__").next().unwrap_or(t);
            pick(format!("Alat: {name}"), format!("Tool: {name}"))
        }
        t => pick(format!("Koristi {t}"), format!("Using {t}")),
    }
}

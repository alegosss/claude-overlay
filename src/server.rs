//! Local HTTP endpoint on 127.0.0.1 that the hook program talks to.
//! A random token in %APPDATA%\claude-overlay\server.json guards it.

use crate::{AppWindow, Shared, schedule_refresh};
use serde_json::{Value, json};
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use tiny_http::{Header, Method, Response, Server};

fn random_token() -> String {
    let mut out = String::new();
    for i in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i ^ std::process::id() as u64);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

pub fn start(state: Shared, weak: slint::Weak<AppWindow>) {
    let server = match Server::http("127.0.0.1:0") {
        Ok(s) => s,
        Err(_) => return,
    };
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let token = random_token();
    let info = json!({ "port": port, "token": token, "pid": std::process::id() });
    let dir = crate::settings::data_dir();
    let _ = std::fs::write(dir.join("server.json"), info.to_string());

    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let ok_token = req
                .headers()
                .iter()
                .any(|h| h.field.equiv("X-Token") && h.value.as_str() == token);
            if !ok_token {
                let _ = req.respond(Response::empty(403));
                continue;
            }
            let mut body = String::new();
            let _ = req.as_reader().take(4 << 20).read_to_string(&mut body);
            let url = req.url().to_string();
            let method = req.method().clone();
            // Troubleshooting log: create %APPDATA%\claude-overlay\debug.flag to turn it on.
            if cfg!(debug_assertions) || dir.join("debug.flag").exists() {
                use std::io::Write;
                let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let p = &v["payload"];
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("debug.log")) {
                    // A stop's background tasks decide "working" or "done": log their type and status.
                    let bg: Vec<String> = p["background_tasks"]
                        .as_array()
                        .map(|a| a.iter().map(|t| format!("{}:{}", t["type"].as_str().unwrap_or("?"), t["status"].as_str().unwrap_or("?"))).collect())
                        .unwrap_or_default();
                    let _ = writeln!(f, "{} {} {} {} {}{}", url, v["entry"], p["hook_event_name"], p["tool_name"], p["session_id"], if bg.is_empty() { String::new() } else { format!(" bg=[{}]", bg.join(",")) });
                }
            }
            // Test hooks for the updater (they need the window as well); debug builds only.
            #[cfg(debug_assertions)]
            match url.as_str() {
                "/dev/update-check" => crate::update::check(&state, &weak, true),
                "/dev/update-install" => crate::update::install(&state, &weak),
                _ => {}
            }
            let (status, out, changed) = route(&state, &method, &url, &body);
            let mut resp = Response::from_string(out).with_status_code(status);
            if let Ok(h) = Header::from_bytes("Content-Type", "application/json") {
                resp = resp.with_header(h);
            }
            let _ = req.respond(resp);
            if changed {
                schedule_refresh(weak.clone(), state.clone());
            }
        }
    });
}

/// Returns (status, body, state changed).
fn route(state: &Shared, method: &Method, url: &str, body: &str) -> (u16, String, bool) {
    let parse = || serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    match (method, url) {
        (Method::Get, "/health") => (200, "{\"ok\":true}".into(), false),
        (Method::Post, "/event") => {
            let v = parse();
            let mut st = state.lock().unwrap();
            if v["kind"] == "statusline" {
                st.apply_statusline(&v["payload"]);
            } else if v["kind"] == "remote" {
                st.mark_remote(v["entry"].as_str().unwrap_or(""), &v["payload"]);
            } else {
                st.apply_event(v["entry"].as_str().unwrap_or(""), &v["payload"], false);
            }
            (200, "{}".into(), true)
        }
        (Method::Post, "/ask") => {
            let v = parse();
            let mut st = state.lock().unwrap();
            let wants = st.settings.answer;
            let wait = st.settings.wait_secs();
            match st.apply_event(v["entry"].as_str().unwrap_or(""), &v["payload"], wants) {
                Some(id) => (200, json!({ "id": id, "wait": wait }).to_string(), true),
                None => (200, "{\"skip\":true}".into(), true),
            }
        }
        (Method::Get, u) if u.starts_with("/answer/") => {
            let id: u64 = u["/answer/".len()..].parse().unwrap_or(0);
            let mut st = state.lock().unwrap();
            match st.poll(id) {
                Ok(Some(a)) => (200, a.to_string(), false),
                Ok(None) => (202, "{}".into(), false),
                Err(()) => (404, "{}".into(), false),
            }
        }
        (Method::Post, u) if u.starts_with("/cancel/") => {
            let id: u64 = u["/cancel/".len()..].parse().unwrap_or(0);
            state.lock().unwrap().cancel(id);
            (200, "{}".into(), true)
        }
        // Test hooks for clicking the UI from scripts; debug builds only.
        #[cfg(debug_assertions)]
        (Method::Post, u) if u.starts_with("/dev/") => {
            let mut st = state.lock().unwrap();
            let arg = u.rsplit('/').next().unwrap_or("");
            match u.split('/').nth(2).unwrap_or("") {
                "pick" => st.pick_option(arg.parse().unwrap_or(0)),
                "other" => {
                    st.set_other(body);
                }
                "send" => st.send_question(),
                "allow" => st.answer_permission(json!({ "behavior": "allow" })),
                "always" => st.answer_permission(json!({ "behavior": "allow", "always": true })),
                "deny" => st.answer_permission(json!({ "behavior": "deny" })),
                "zoom" => {
                    st.settings.zoom = arg.parse().unwrap_or(0);
                    st.settings.save();
                    let _ = slint::invoke_from_event_loop(crate::win::restart);
                }
                "autostart" => {
                    crate::win::set_autostart(arg == "1");
                    st.autostart = crate::win::autostart_on();
                    return (200, json!({ "on": st.autostart }).to_string(), true);
                }
                "park" => {
                    st.park();
                }
                "focus" => {
                    st.focus_pending(arg);
                }
                "pin" => st.toggle_pin(arg.to_string()),
                "back" => {
                    st.hand_back();
                }
                // Open a session's task list, as a click on its row does.
                "plan" => {
                    st.settings.expanded = true;
                    st.plan_open = Some(arg.to_string()).filter(|a| !a.is_empty());
                }
                "settings" => {
                    if let Ok(s) = serde_json::from_str(body) {
                        st.settings = s;
                    }
                    st.in_settings = arg == "open";
                }
                _ => return (404, "{}".into(), false),
            }
            (200, "{}".into(), true)
        }
        _ => (404, "{}".into(), false),
    }
}

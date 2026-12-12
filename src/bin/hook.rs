//! claude-overlay-hook: the tiny program Claude Code runs for each hook event.
//!
//! It forwards the event to the overlay on 127.0.0.1 and, for questions and
//! permission requests, waits for the answer the user gives in the overlay.
//! If the overlay is not running, it exits at once and prints nothing, so
//! Claude Code carries on exactly as without it.
//!
//! `claude-overlay-hook statusline` is the status line command: it forwards the
//! 5-hour and weekly limits and prints a short line.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

struct Server {
    port: u16,
    token: String,
}

fn server() -> Option<Server> {
    let dir = std::env::var("APPDATA").ok()?;
    let name = if cfg!(debug_assertions) { "claude-overlay-dev" } else { "claude-overlay" };
    let text = std::fs::read_to_string(format!("{dir}\\{name}\\server.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    Some(Server {
        port: v["port"].as_u64()? as u16,
        token: v["token"].as_str()?.to_string(),
    })
}

/// One HTTP/1.1 request over a fresh connection. Returns (status, body).
fn http(s: &Server, method: &str, path: &str, body: &str, timeout: Duration) -> Option<(u16, String)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], s.port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        s.token,
        body.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    let status: u16 = text.split_whitespace().nth(1)?.parse().ok()?;
    let body = text.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
    Some((status, body))
}

/// Which app runs the session. The VS Code extension runs its own claude.exe
/// from `.vscode\extensions`, which tells it apart even when the entry point
/// variable is missing.
fn entry() -> String {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let exec = format!("{} {}", var("CLAUDE_CODE_EXECPATH"), std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()).to_lowercase();
    let entry = var("CLAUDE_CODE_ENTRYPOINT");
    if exec.contains("\\.vscode\\extensions") || exec.contains("/.vscode/extensions") {
        return "claude-vscode".into();
    }
    if !entry.is_empty() && entry != "cli" && entry != "sdk-cli" {
        return entry;
    }
    if !var("VSCODE_PID").is_empty() || var("TERM_PROGRAM") == "vscode" {
        return "claude-vscode".into();
    }
    if entry.is_empty() { "cli".into() } else { entry }
}

fn statusline(payload: &Value) {
    if let Some(s) = server() {
        let body = json!({ "kind": "statusline", "entry": entry(), "payload": payload }).to_string();
        let _ = http(&s, "POST", "/event", &body, Duration::from_millis(500));
    }
    let rl = &payload["rate_limits"];
    let mut parts = Vec::new();
    if let Some(p) = rl["five_hour"]["used_percentage"].as_f64() {
        parts.push(format!("5h {p:.0}%"));
    }
    if let Some(p) = rl["seven_day"]["used_percentage"].as_f64() {
        parts.push(format!("7d {p:.0}%"));
    }
    let model = payload["model"]["display_name"].as_str().unwrap_or("");
    let mut line = model.to_string();
    if !parts.is_empty() {
        if !line.is_empty() {
            line.push_str(" · ");
        }
        line.push_str(&parts.join(" · "));
    }
    println!("{line}");
}

fn main() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let payload: Value = serde_json::from_str(&input).unwrap_or(Value::Null);

    match std::env::args().nth(1).as_deref() {
        Some("statusline") => {
            statusline(&payload);
            return;
        }
        // From the plugin's limits module: {"rate_limits": {...}}
        Some("limits") => {
            if let Some(s) = server() {
                let body = json!({ "kind": "statusline", "entry": entry(), "payload": payload }).to_string();
                let _ = http(&s, "POST", "/event", &body, Duration::from_millis(500));
            }
            return;
        }
        // From the plugin module: it was loaded into a session (start or reload).
        Some("hello") => {
            if let Some(s) = server() {
                let mut p = payload.clone();
                p["hook_event_name"] = json!("SessionStart");
                let body = json!({ "entry": entry(), "payload": p }).to_string();
                let _ = http(&s, "POST", "/event", &body, Duration::from_millis(500));
            }
            return;
        }
        // From the plugin module: a Remote Control message reached this session.
        Some("remote") => {
            if let Some(s) = server() {
                let body = json!({ "kind": "remote", "entry": entry(), "payload": payload }).to_string();
                let _ = http(&s, "POST", "/event", &body, Duration::from_millis(500));
            }
            return;
        }
        _ => {}
    }
    let Some(s) = server() else { return };

    let event = payload["hook_event_name"].as_str().unwrap_or("");
    let tool = payload["tool_name"].as_str().unwrap_or("");
    let is_question = event == "PreToolUse" && tool == "AskUserQuestion";
    let is_permission = event == "PermissionRequest" && tool != "AskUserQuestion";
    // The turn ends: if it ended with a suggestion (desktop app), the overlay
    // may ask it; the answer makes Claude carry on with it.
    let is_stop = event == "Stop";
    let body = json!({ "entry": entry(), "payload": payload }).to_string();

    if !is_question && !is_permission && !is_stop {
        let _ = http(&s, "POST", "/event", &body, Duration::from_millis(500));
        return;
    }

    // Ask the overlay. It answers {"id", "wait"} or {"skip": true}.
    let Some((200, resp)) = http(&s, "POST", "/ask", &body, Duration::from_millis(800)) else { return };
    let Ok(resp) = serde_json::from_str::<Value>(&resp) else { return };
    if resp["skip"].as_bool() == Some(true) {
        return;
    }
    let Some(id) = resp["id"].as_u64() else { return };
    let wait = resp["wait"].as_u64().unwrap_or(300).min(590);
    let deadline = Instant::now() + Duration::from_secs(wait);
    let mut failures = 0;

    let answer = loop {
        if Instant::now() >= deadline {
            let _ = http(&s, "POST", &format!("/cancel/{id}"), "", Duration::from_millis(500));
            return; // back to Claude's own dialog
        }
        std::thread::sleep(Duration::from_millis(350));
        match http(&s, "GET", &format!("/answer/{id}"), "", Duration::from_millis(800)) {
            Some((200, b)) => match serde_json::from_str::<Value>(&b) {
                Ok(v) => break v,
                Err(_) => return,
            },
            Some((202, _)) => failures = 0,
            Some(_) => return, // gone: cancelled in the overlay
            None => {
                failures += 1;
                if failures >= 4 {
                    return; // overlay closed
                }
            }
        }
    };

    // "Open the session": let Claude's own dialog handle it.
    if answer["open_app"].as_bool() == Some(true) {
        return;
    }

    let out = if is_stop {
        let Some((q, a)) = answer["answers"].as_object().and_then(|m| m.iter().next()) else { return };
        let a = a.as_str().unwrap_or("");
        json!({
            "decision": "block",
            "reason": format!("The user answered your question \"{q}\" with: \"{a}\" (they picked it in the Claude overlay, which works like your own next-step buttons). Treat it as the user's reply and continue.")
        })
    } else if is_question {
        let mut input = payload["tool_input"].clone();
        if !input.is_object() {
            return;
        }
        input["answers"] = answer["answers"].clone();
        json!({ "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "allow",
            "permissionDecisionReason": "Answered in Claude overlay",
            "updatedInput": input
        }})
    } else if answer["behavior"] == "allow" {
        let mut decision = json!({ "behavior": "allow" });
        if answer["always"].as_bool() == Some(true) {
            if let Some(sugg) = payload.get("permission_suggestions").filter(|v| v.is_array()) {
                decision["updatedPermissions"] = sugg.clone();
            }
        }
        json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } })
    } else {
        let msg = answer["message"].as_str().unwrap_or("The user denied this in Claude overlay.");
        json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest",
            "decision": { "behavior": "deny", "message": msg } } })
    };
    println!("{out}");
}

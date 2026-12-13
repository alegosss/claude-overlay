//! Setup: installs the overlay for the current user from the one exe people
//! download, and removes it again.
//!
//! Install = copy this exe to %LOCALAPPDATA%\Programs\Claude Overlay, unpack
//! the Claude Code plugin next to it (its hook program is built into this exe),
//! register it with the `claude` CLI, and optionally the status line, start
//! with Windows and shortcuts. Every step can be run again safely.
//!
//! For tests: CLAUDE_OVERLAY_INSTALL_DIR moves the install folder and
//! CLAUDE_CONFIG_DIR (Claude Code's own) moves ~/.claude.

use crate::win::{CREATE_NO_WINDOW, wide};
use serde_json::{Value, json};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PLUGIN_ID: &str = "claude-overlay@claude-overlay";
const MARKETPLACE: &str = "claude-overlay";
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ClaudeOverlay";
const LNK_NAME: &str = "Claude Overlay.lnk";

const HOOK_EXE: &[u8] = include_bytes!(env!("HOOK_EXE"));
const PLUGIN_FILES: &[(&str, &str)] = &[
    (".claude-plugin/marketplace.json", include_str!("../.claude-plugin/marketplace.json")),
    ("plugin/.claude-plugin/plugin.json", include_str!("../plugin/.claude-plugin/plugin.json")),
    ("plugin/hooks/hooks.json", include_str!("../plugin/hooks/hooks.json")),
    ("plugin/hooks/limits.ts", include_str!("../plugin/hooks/limits.ts")),
];

pub fn install_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CLAUDE_OVERLAY_INSTALL_DIR") {
        return PathBuf::from(d);
    }
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Programs").join("Claude Overlay")
}

pub fn installed_exe() -> PathBuf {
    install_dir().join("claude-overlay.exe")
}

fn hook_path() -> PathBuf {
    install_dir().join("plugin").join("bin").join("claude-overlay-hook.exe")
}

fn claude_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CLAUDE_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into())).join(".claude")
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    norm(a) == norm(b)
}

/// This process is the installed copy.
pub fn running_installed() -> bool {
    std::env::current_exe().is_ok_and(|e| same_path(&e, &installed_exe()))
}

pub fn is_installed() -> bool {
    installed_exe().exists()
}

// ---------- Claude Code CLI ----------

/// The `claude` command and its version, if Claude Code is installed.
pub fn find_claude() -> Option<(PathBuf, String)> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Ok(home) = std::env::var("USERPROFILE") {
        dirs.push(PathBuf::from(&home).join(".local").join("bin"));
    }
    if let Ok(a) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(a).join("npm"));
    }
    for d in dirs {
        for name in ["claude.exe", "claude.cmd"] {
            let p = d.join(name);
            if p.is_file() {
                // One that won't run (a broken shim): try the next.
                let Ok(out) = Command::new(&p).arg("--version").creation_flags(CREATE_NO_WINDOW).output() else { continue };
                let v = String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or("").to_string();
                return Some((p, v));
            }
        }
    }
    None
}

fn claude(cli: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new(cli).args(args).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let msg = if err.trim().is_empty() { String::from_utf8_lossy(&out.stdout).to_string() } else { err.to_string() };
    Err(msg.trim().lines().last().unwrap_or("claude failed").to_string())
}

// ---------- steps ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Files,
    Plugin,
    StatusLine,
    Autostart,
    StartMenu,
    Desktop,
    Data,
}

impl Step {
    pub fn id(self) -> i32 {
        self as i32
    }
}

#[derive(Clone, Copy)]
pub struct Options {
    pub status_line: bool,
    pub autostart: bool,
    pub start_menu: bool,
    pub desktop: bool,
    /// Uninstall only: also delete settings and saved limits.
    pub remove_data: bool,
}

/// Ok(note): note is shown under the step ("" = nothing to add).
pub type Outcome = Result<String, String>;

pub fn install_steps(o: &Options) -> Vec<Step> {
    let mut v = vec![Step::Files, Step::Plugin];
    if o.status_line {
        v.push(Step::StatusLine);
    }
    v.push(Step::Autostart); // also switches it off when unticked
    v.push(Step::StartMenu);
    v.push(Step::Desktop);
    v
}

pub fn uninstall_steps(o: &Options) -> Vec<Step> {
    let mut v = vec![Step::Plugin, Step::StatusLine, Step::Autostart, Step::StartMenu, Step::Files];
    if o.remove_data {
        v.push(Step::Data);
    }
    v
}

pub fn run_install(step: Step, o: &Options, cli: Option<&Path>) -> Outcome {
    match step {
        Step::Files => install_files(),
        Step::Plugin => {
            let cli = cli.ok_or("Claude Code (claude) not found")?;
            let dir = install_dir();
            // A marketplace of the same name may point at an older place.
            let _ = claude(cli, &["plugin", "marketplace", "remove", MARKETPLACE]);
            claude(cli, &["plugin", "marketplace", "add", &dir.to_string_lossy()])?;
            let _ = claude(cli, &["plugin", "uninstall", PLUGIN_ID]);
            claude(cli, &["plugin", "install", PLUGIN_ID, "--scope", "user"])?;
            Ok(String::new())
        }
        Step::StatusLine => set_status_line(true),
        Step::Autostart => {
            crate::win::set_autostart_exe(o.autostart.then(installed_exe).as_deref());
            Ok(String::new())
        }
        Step::StartMenu => shortcut("startmenu", o.start_menu),
        Step::Desktop => shortcut("desktop", o.desktop),
        Step::Data => Ok(String::new()),
    }
}

pub fn run_uninstall(step: Step, cli: Option<&Path>) -> Outcome {
    match step {
        Step::Plugin => {
            let Some(cli) = cli else { return Ok("Claude Code not found: nothing to remove".into()) };
            let _ = claude(cli, &["plugin", "uninstall", PLUGIN_ID]);
            let _ = claude(cli, &["plugin", "marketplace", "remove", MARKETPLACE]);
            Ok(String::new())
        }
        Step::StatusLine => set_status_line(false),
        Step::Autostart => {
            crate::win::set_autostart_exe(None);
            Ok(String::new())
        }
        Step::StartMenu | Step::Desktop => {
            shortcut("startmenu", false)?;
            shortcut("desktop", false)
        }
        Step::Files => {
            stop_other_copies();
            reg_delete_tree(UNINSTALL_KEY);
            let dir = install_dir();
            // What isn't locked goes now; our own running exe goes after exit.
            let _ = std::fs::remove_dir_all(&dir);
            Ok(String::new())
        }
        Step::Data => {
            let base = std::env::var("APPDATA").unwrap_or_default();
            let _ = std::fs::remove_dir_all(PathBuf::from(base).join("claude-overlay"));
            Ok(String::new())
        }
    }
}

/// After uninstalling from the installed copy: delete its folder once we exit.
pub fn delete_dir_after_exit() {
    let dir = install_dir();
    if !dir.exists() {
        return;
    }
    let cmd = format!("ping 127.0.0.1 -n 3 >nul & rmdir /s /q \"{}\"", dir.display());
    let _ = Command::new("cmd").arg("/c").raw_arg(cmd).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW).spawn();
}

/// Starts the installed overlay (normal mode).
pub fn launch_installed() {
    let _ = Command::new(installed_exe()).current_dir(install_dir()).spawn();
}

/// `--update`: the new version, downloaded by the old one, installs itself
/// without a window. Only the program, the hook and the plugin change; start
/// with Windows, shortcuts and the status line stay as the user set them.
/// Then the overlay starts again (`--restart` waits for the old copy).
pub fn apply_update() {
    // The old overlay quits as soon as it started this copy.
    std::thread::sleep(std::time::Duration::from_millis(500));
    stop_other_copies();
    let mut log = vec![format!("update to {}", env!("CARGO_PKG_VERSION"))];
    let opts = Options { status_line: false, autostart: false, start_menu: false, desktop: false, remove_data: false };
    match install_files() {
        Ok(_) => {
            let cli = find_claude().map(|(p, _)| p);
            log.push(match run_install(Step::Plugin, &opts, cli.as_deref()) {
                Ok(_) => "plugin: ok".into(),
                Err(e) => format!("plugin: {e}"),
            });
        }
        Err(e) => log.push(format!("files: {e}")),
    }
    let _ = std::fs::write(crate::settings::data_dir().join("update.log"), log.join("\n"));
    let _ = Command::new(installed_exe()).arg("--restart").current_dir(install_dir()).spawn();
}

// ---------- files ----------

/// Writes a file; if it is a running exe (locked), moves that aside first
/// (Windows allows renaming a running exe) and writes the new one in its place.
fn put(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    if std::fs::write(path, bytes).is_ok() {
        return Ok(());
    }
    let old = path.with_extension(format!("old{}", crate::model::now_unix()));
    std::fs::rename(path, &old).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn install_files() -> Outcome {
    // Installing over an existing install is an update: the overlay shows
    // "What's new" once, if the version changed.
    if is_installed() {
        let mut s = crate::settings::Settings::load();
        s.whats_new_pending = true;
        s.save();
    }
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Leftovers moved aside by an earlier update.
    for sub in [dir.clone(), dir.join("plugin").join("bin")] {
        if let Ok(rd) = std::fs::read_dir(&sub) {
            for f in rd.flatten() {
                if f.file_name().to_string_lossy().contains(".old") {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    }
    if !running_installed() {
        stop_other_copies();
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let bytes = std::fs::read(&me).map_err(|e| e.to_string())?;
        put(&installed_exe(), &bytes)?;
    }
    put(&hook_path(), HOOK_EXE)?;
    for (rel, text) in PLUGIN_FILES {
        put(&dir.join(rel), text.as_bytes())?;
    }
    register_uninstall();
    Ok(dir.display().to_string())
}

/// Ends other running copies of the installed overlay (so its exe can be replaced or removed).
fn stop_other_copies() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW,
        TerminateProcess, WaitForSingleObject,
    };
    let target = installed_exe();
    let me = std::process::id();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let name = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]);
            if e.th32ProcessID != me && name.eq_ignore_ascii_case("claude-overlay.exe") {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, e.th32ProcessID);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
                        if same_path(&path, &target) {
                            TerminateProcess(h, 0);
                            WaitForSingleObject(h, 3000);
                        }
                    }
                    CloseHandle(h);
                }
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
}

// ---------- status line ----------

fn is_ours(v: &Value) -> bool {
    v["command"].as_str().is_some_and(|c| c.contains("claude-overlay-hook"))
}

/// on: set it if there is none, or repoint ours. off: remove it if it is ours.
fn set_status_line(on: bool) -> Outcome {
    let path = claude_dir().join("settings.json");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut json: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&text).map_err(|e| format!("settings.json: {e}"))?
    };
    let cur = json.get("statusLine").cloned();
    let ours = cur.as_ref().is_some_and(is_ours);
    if on {
        if cur.is_some() && !ours {
            return Ok("kept".into());
        }
        let cmd = format!("\"{}\" statusline", hook_path().to_string_lossy().replace('\\', "/"));
        json["statusLine"] = json!({ "type": "command", "command": cmd });
    } else {
        if !ours {
            return Ok(String::new());
        }
        json.as_object_mut().map(|o| o.remove("statusLine"));
    }
    if path.exists() {
        let bak = path.with_file_name("settings.json.bak-overlay");
        if !bak.exists() {
            let _ = std::fs::copy(&path, bak);
        }
    }
    let _ = std::fs::create_dir_all(claude_dir());
    let out = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    std::fs::write(&path, out + "\n").map_err(|e| format!("settings.json: {e}"))?;
    Ok(String::new())
}

// ---------- registry ----------

fn reg_set_sz(key: &str, name: &str, value: &str) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    let (k, n, v) = (wide(key), wide(name), wide(value));
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as *const _, (v.len() * 2) as u32) };
}

fn reg_set_dword(key: &str, name: &str, value: u32) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
    let (k, n) = (wide(key), wide(name));
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_DWORD, &value as *const u32 as *const _, 4) };
}

fn reg_delete_tree(key: &str) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    let k = wide(key);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, k.as_ptr()) };
}

/// Listed in Windows Settings > Apps, with Uninstall pointing back at us.
fn register_uninstall() {
    // Tests use their own install folder: leave the real entry alone.
    if std::env::var("CLAUDE_OVERLAY_INSTALL_DIR").is_ok() {
        return;
    }
    let exe = installed_exe().display().to_string();
    reg_set_sz(UNINSTALL_KEY, "DisplayName", "Claude Overlay");
    reg_set_sz(UNINSTALL_KEY, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    reg_set_sz(UNINSTALL_KEY, "DisplayIcon", &format!("{exe},0"));
    reg_set_sz(UNINSTALL_KEY, "InstallLocation", &install_dir().display().to_string());
    reg_set_sz(UNINSTALL_KEY, "UninstallString", &format!("\"{exe}\" --uninstall"));
    reg_set_dword(UNINSTALL_KEY, "NoModify", 1);
    reg_set_dword(UNINSTALL_KEY, "NoRepair", 1);
}

// ---------- shortcuts ----------

/// Creates or removes the Start menu / desktop shortcut (through the shell's
/// own WScript.Shell, which knows where a redirected desktop really is).
fn shortcut(place: &str, on: bool) -> Outcome {
    let script = r#"
$folder = if ($env:CO_PLACE -eq 'desktop') { [Environment]::GetFolderPath('Desktop') } else { [Environment]::GetFolderPath('Programs') }
$lnk = Join-Path $folder $env:CO_NAME
if ($env:CO_ON -eq '1') {
  $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
  $s.TargetPath = $env:CO_EXE; $s.WorkingDirectory = $env:CO_DIR; $s.IconLocation = "$($env:CO_EXE),0"
  $s.Description = 'Claude Overlay'; $s.Save()
} elseif (Test-Path -LiteralPath $lnk) { Remove-Item -LiteralPath $lnk -Force }
"#;
    // Tests use their own install folder: don't touch the real desktop.
    if std::env::var("CLAUDE_OVERLAY_INSTALL_DIR").is_ok() {
        return Ok("test".into());
    }
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("CO_PLACE", place)
        .env("CO_ON", if on { "1" } else { "0" })
        .env("CO_NAME", LNK_NAME)
        .env("CO_EXE", installed_exe())
        .env("CO_DIR", install_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::new())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("shortcut failed").to_string())
    }
}

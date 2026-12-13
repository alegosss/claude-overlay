//! Windows-specific bits: single instance, window style and placement,
//! local time, sound, and bringing a session's app to the front.

use crate::AppWindow;
use slint::ComponentHandle;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// Process creation flag: no console window for a child process.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A string as UTF-16 with a closing zero, for Win32.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn single_instance() -> bool {
    let name = wide(if cfg!(debug_assertions) { "Local\\ClaudeOverlayDevInstance" } else { "Local\\ClaudeOverlaySingleInstance" });
    unsafe {
        let h = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if h.is_null() {
            return false;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Let go, so the mutex disappears once the other copy exits.
            windows_sys::Win32::Foundation::CloseHandle(h);
            return false;
        }
        true
    }
}

fn hwnd(window: &slint::Window) -> Option<HWND> {
    use slint::winit_030::WinitWindowAccessor;
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window
        .with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
            _ => None,
        })
        .flatten()
}

/// No taskbar button, rounded Windows 11 corners, never steals focus on show.
pub fn style_window(app: &AppWindow) {
    use slint::winit_030::WinitWindowAccessor;
    use slint::winit_030::winit::platform::windows::WindowExtWindows;
    app.window().with_winit_window(|w| w.set_skip_taskbar(true));
    if let Some(h) = hwnd(app.window()) {
        unsafe {
            let ex = wm::GetWindowLongPtrW(h, wm::GWL_EXSTYLE);
            wm::SetWindowLongPtrW(h, wm::GWL_EXSTYLE, ex | (wm::WS_EX_TOOLWINDOW as isize));
            // No system menu / min / max: otherwise Windows draws a close "X"
            // over the glass when the pointer comes near the top edge.
            let st = wm::GetWindowLongPtrW(h, wm::GWL_STYLE);
            let strip = (wm::WS_SYSMENU | wm::WS_MINIMIZEBOX | wm::WS_MAXIMIZEBOX) as isize;
            wm::SetWindowLongPtrW(h, wm::GWL_STYLE, st & !strip);
            windows_sys::Win32::UI::Shell::SetWindowSubclass(h, Some(stay_active), 1, 0);
        }
    }
    round_corners(app.window());
}

/// Windows draws a deeper shadow under the active window and a faint one once
/// you click elsewhere; the overlay always looks active, so its shadow stays the same.
unsafe extern "system" fn stay_active(h: HWND, msg: u32, wp: usize, lp: isize, _id: usize, _data: usize) -> isize {
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    unsafe {
        if msg == wm::WM_NCACTIVATE {
            return DefSubclassProc(h, msg, 1, lp);
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

/// Rounded Windows 11 corners. Call once the native window exists; the frame
/// change makes Windows redraw the square corners it drew first.
pub fn round_corners(window: &slint::Window) {
    let Some(h) = hwnd(window) else { return };
    unsafe {
        let pref: i32 = windows_sys::Win32::Graphics::Dwm::DWMWCP_ROUND;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            h,
            windows_sys::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const i32 as *const _,
            4,
        );
        wm::SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0,
            wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE | wm::SWP_FRAMECHANGED);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub blur: bool,
    pub dark: bool,
    pub click_through: bool,
}

thread_local! {
    static APPLIED: std::cell::Cell<Option<Look>> = const { std::cell::Cell::new(None) };
}

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    color: u32,
    animation: u32,
}

#[repr(C)]
struct CompositionData {
    attrib: u32,
    data: *mut core::ffi::c_void,
    size: usize,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowCompositionAttribute(hwnd: HWND, data: *mut CompositionData) -> i32;
}

pub fn ctrl_held() -> bool {
    unsafe { (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) as u16 & 0x8000) != 0 }
}

/// Background blur (Windows 11 acrylic behind the translucent background),
/// no native border, and click-through. Only touches the window when something changed.
pub fn apply_look(app: &AppWindow, look: Look) {
    use slint::winit_030::WinitWindowAccessor;
    use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
    if APPLIED.with(|a| a.get()) == Some(look) {
        return;
    }
    let Some(h) = hwnd(app.window()) else { return };
    APPLIED.with(|a| a.set(Some(look)));
    no_border(app);
    app.window().with_winit_window(|w| {
        let _ = w.set_cursor_hittest(!look.click_through);
    });
    unsafe {
        let dark: i32 = look.dark as i32;
        DwmSetWindowAttribute(h, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &dark as *const i32 as *const _, 4);
        // The system backdrop (DWMWA_SYSTEMBACKDROP_TYPE) turns into a flat
        // colour whenever the window is not focused, and the overlay never is.
        // So keep it off and use the acrylic accent, which always blurs.
        let backdrop: i32 = 1;
        DwmSetWindowAttribute(h, 38, &backdrop as *const i32 as *const _, 4);
        let margins = windows_sys::Win32::UI::Controls::MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 0 };
        DwmExtendFrameIntoClientArea(h, &margins);

        // ACCENT_ENABLE_ACRYLICBLURBEHIND (4): strong blur plus a faint tint
        // (0xAABBGGRR); our own translucent background sits on top of it.
        let (state, tint) = if look.blur { (4, if look.dark { 0x20_1f1b1b } else { 0x20_f9f7f7 }) } else { (0, 0) };
        let mut policy = AccentPolicy { state, flags: 2, color: tint, animation: 0 };
        let mut data = CompositionData {
            attrib: 19, // WCA_ACCENT_POLICY
            data: &mut policy as *mut AccentPolicy as *mut _,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        SetWindowCompositionAttribute(h, &mut data);
    }
}

/// No native 1px border: it is opaque, so on a translucent overlay it showed
/// as a lighter line around the edge and the rounded corners. The shadow
/// still sets the overlay off from what is behind it.
pub fn no_border(app: &AppWindow) {
    if let Some(h) = hwnd(app.window()) {
        let color: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        unsafe {
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                h,
                windows_sys::Win32::Graphics::Dwm::DWMWA_BORDER_COLOR as u32,
                &color as *const u32 as *const _,
                4,
            );
        }
    }
}

/// The primary monitor's work area (screen minus taskbar), in physical pixels.
pub fn work_area() -> RECT {
    let mut wa = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    unsafe {
        wm::SystemParametersInfoW(wm::SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut _, 0);
    }
    wa
}

/// Usable screen height in logical pixels (for the scrolling settings page).
pub fn work_height(app: &AppWindow) -> f32 {
    let wa = work_area();
    (wa.bottom - wa.top) as f32 / app.window().scale_factor()
}

thread_local! {
    /// The position and height we last gave the window.
    static LAST: std::cell::Cell<Option<(i32, i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// Where the window is now, as (x, anchor y, anchored at the bottom):
/// in the lower half of the screen it grows upwards.
pub fn current_anchor(app: &AppWindow) -> (i32, i32, bool) {
    let wa = work_area();
    let p = app.window().position();
    let h = match LAST.with(|l| l.get()) {
        Some((x, y, h)) if x == p.x && y == p.y => h,
        _ => app.window().size().height as i32,
    };
    let bottom = p.y + h / 2 > (wa.top + wa.bottom) / 2;
    (p.x, if bottom { p.y + h } else { p.y }, bottom)
}

/// Puts the window in a corner of the primary monitor's work area, or,
/// when moved by hand, where the user left it.
pub fn place(app: &AppWindow, corner: u8, free: Option<(i32, i32, bool)>) {
    let wa = work_area();
    // Use the height the UI asked for (it animates), not the lagging native size.
    let scale = app.window().scale_factor();
    let margin = (12.0 * scale) as i32;
    let w = app.window().size().width as i32;
    let h = (app.get_shown_height() * scale).round() as i32;
    let (x, y) = match free {
        Some((x, ay, bottom)) => {
            let y = if bottom { ay - h } else { ay };
            (x.clamp(wa.left, (wa.right - w).max(wa.left)), y.clamp(wa.top, (wa.bottom - h).max(wa.top)))
        }
        None => (
            if corner.is_multiple_of(2) { wa.left + margin } else { wa.right - w - margin },
            if corner < 2 { wa.top + margin } else { wa.bottom - h - margin },
        ),
    };
    LAST.with(|l| l.set(Some((x, y, h))));
    app.window().set_position(slint::PhysicalPosition::new(x, y));
}

/// The mouse is over the overlay.
pub fn cursor_inside(app: &AppWindow) -> bool {
    let Some(h) = hwnd(app.window()) else { return false };
    unsafe {
        let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        wm::GetCursorPos(&mut p) != 0
            && wm::GetWindowRect(h, &mut r) != 0
            && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
    }
}

/// Size setting: Slint reads its scale factor once, at start-up, so the
/// overlay is started with the system scale times `z` (a restart applies it).
pub fn set_zoom_env(z: f32) {
    if (z - 1.0).abs() < 0.001 {
        // A restart inherits the old copy's environment: drop its zoom.
        // SAFETY: called first thing in main, before any other thread exists.
        unsafe { std::env::remove_var("SLINT_SCALE_FACTOR") };
        return;
    }
    let sys = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
    // SAFETY: called first thing in main, before any other thread exists.
    unsafe { std::env::set_var("SLINT_SCALE_FACTOR", format!("{}", sys * z)) };
}

/// Starts a fresh copy of the overlay (it waits for this one to exit).
pub fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--restart").env_remove("SLINT_SCALE_FACTOR").spawn();
    }
    let _ = slint::quit_event_loop();
}

/// Starts a native window drag (the user pressed on the top bar).
pub fn drag(app: &AppWindow) {
    use slint::winit_030::WinitWindowAccessor;
    app.window().with_winit_window(|w| {
        let _ = w.drag_window();
    });
}

/// Hides or shows the window without taking focus.
pub fn set_visible(app: &AppWindow, visible: bool) {
    if let Some(h) = hwnd(app.window()) {
        unsafe {
            let now = wm::IsWindowVisible(h) != 0;
            if now != visible {
                wm::ShowWindow(h, if visible { wm::SW_SHOWNOACTIVATE } else { wm::SW_HIDE });
            }
        }
    }
}

/// Gives the overlay keyboard focus (after the shortcut), so 1–4 work.
pub fn focus_self(app: &AppWindow) {
    if let Some(h) = hwnd(app.window()) {
        unsafe {
            wm::SetForegroundWindow(h);
        }
    }
}

/// True while a full-screen game, video or presentation is in front.
pub fn fullscreen_busy() -> bool {
    use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
    let mut st = 0;
    unsafe {
        if SHQueryUserNotificationState(&mut st) != 0 {
            return false;
        }
    }
    // 2 busy (full-screen app), 3 Direct3D full screen, 4 presentation mode
    matches!(st, 2..=4)
}

static HOTKEY_TID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const WM_APP_HOTKEY: u32 = wm::WM_APP + 1;

/// Listens for the global shortcut on its own thread.
pub fn hotkey_thread(initial: u8, on_press: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey};
        HOTKEY_TID.store(windows_sys::Win32::System::Threading::GetCurrentThreadId(), std::sync::atomic::Ordering::SeqCst);
        let register = |k: u8| {
            UnregisterHotKey(std::ptr::null_mut(), 1);
            match k {
                1 => RegisterHotKey(std::ptr::null_mut(), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x43),
                2 => RegisterHotKey(std::ptr::null_mut(), 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x20),
                _ => 0,
            };
        };
        register(initial);
        let mut msg: wm::MSG = std::mem::zeroed();
        while wm::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == wm::WM_HOTKEY {
                on_press();
            } else if msg.message == WM_APP_HOTKEY {
                register(msg.wParam as u8);
            }
        }
    });
}

pub fn set_hotkey(k: u8) {
    let tid = HOTKEY_TID.load(std::sync::atomic::Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            wm::PostThreadMessageW(tid, WM_APP_HOTKEY, k as usize, 0);
        }
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "Claude overlay";

fn startup_shortcut() -> Option<std::path::PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(std::path::PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Claude overlay.lnk"))
}

/// Starts with Windows: a Run entry (or the installer's Startup shortcut).
pub fn autostart_on() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let (k, v) = (wide(RUN_KEY), wide(RUN_VALUE));
    let found = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == 0
    };
    found || startup_shortcut().is_some_and(|p| p.exists())
}

pub fn set_autostart(on: bool) {
    set_autostart_exe(if on { std::env::current_exe().ok() } else { None }.as_deref());
}

/// Run entry pointing at `exe`, or none. Setup uses it for the installed copy.
pub fn set_autostart_exe(exe: Option<&std::path::Path>) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    // Setup tests (own install folder) leave the real entry alone.
    if std::env::var("CLAUDE_OVERLAY_INSTALL_DIR").is_ok() {
        return;
    }
    let (k, v) = (wide(RUN_KEY), wide(RUN_VALUE));
    // One way only: the Run entry. Drop the installer's shortcut either way.
    if let Some(p) = startup_shortcut() {
        let _ = std::fs::remove_file(p);
    }
    unsafe {
        if let Some(exe) = exe {
            let data = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), REG_SZ, data.as_ptr() as *const _, (data.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr());
        }
    }
}

/// (weekday 0 = Sunday, hour, minute) in local time for a Unix timestamp.
pub fn local_time(unix: i64) -> (u16, u16, u16) {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ticks = (unix.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut local: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return (0, 0, 0);
        }
        (local.wDayOfWeek, local.wHour, local.wMinute)
    }
}

pub fn beep() {
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(wm::MB_ICONASTERISK);
    }
}

/// Brings the app that runs a session to the front: VS Code by its folder,
/// the Claude desktop app by its window.
pub fn focus_app(entry: &str, cwd: &str) {
    use std::os::windows::process::CommandExt;
    match entry {
        "VS Code" if !cwd.is_empty() => {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "code", cwd])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        "Desktop" => unsafe {
            let title = wide("Claude");
            let h = wm::FindWindowW(std::ptr::null(), title.as_ptr());
            if !h.is_null() {
                if wm::IsIconic(h) != 0 {
                    wm::ShowWindow(h, wm::SW_RESTORE);
                }
                wm::SetForegroundWindow(h);
            }
        },
        _ => {}
    }
}

/// Opens a web page in the default browser.
pub fn open_url(url: &str) {
    let (op, u) = (wide("open"), wide(url));
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), wm::SW_SHOWNORMAL);
    }
}

//! The icon in the notification area (system tray). Left click shows or hides
//! the overlay, like the shortcut; right click opens a small menu.
//! It runs on its own thread with a hidden window that receives the icon's
//! messages, and adds the icon again when Explorer restarts.

use crate::win::wide;
use crate::{AppWindow, Shared};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

const WM_TRAY: u32 = wm::WM_APP + 7;
const ID_TOGGLE: usize = 1;
const ID_SETTINGS: usize = 2;
const ID_QUIT: usize = 3;
/// Left click on the icon: like the shortcut (a waiting question gets focus).
const ID_CLICK: usize = 4;

static HWND_TRAY: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static CTX: OnceLock<(Shared, slint::Weak<AppWindow>)> = OnceLock::new();

pub fn start(state: Shared, weak: slint::Weak<AppWindow>) {
    if CTX.set((state, weak)).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let class = wide("ClaudeOverlayTray");
        let wc = wm::WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        wm::RegisterClassW(&wc);
        // A hidden top-level window (not message-only: those miss the
        // "TaskbarCreated" broadcast when Explorer restarts).
        let hwnd = wm::CreateWindowExW(wm::WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0,
            std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null());
        if hwnd.is_null() {
            return;
        }
        HWND_TRAY.store(hwnd, Ordering::SeqCst);
        TASKBAR_CREATED.store(wm::RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::SeqCst);
        add_icon(hwnd);
        let mut msg: wm::MSG = std::mem::zeroed();
        while wm::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            wm::TranslateMessage(&msg);
            wm::DispatchMessageW(&msg);
        }
    });
}

unsafe fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid
}

unsafe fn add_icon(hwnd: HWND) {
    unsafe {
        let mut nid = icon_data(hwnd);
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        // The exe's own icon (resource 1, see build.rs), at the small icon size.
        let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let (cx, cy) = (wm::GetSystemMetrics(wm::SM_CXSMICON), wm::GetSystemMetrics(wm::SM_CYSMICON));
        nid.hIcon = wm::LoadImageW(hinst, 1 as _, wm::IMAGE_ICON, cx, cy, 0) as _;
        if nid.hIcon.is_null() {
            nid.hIcon = wm::LoadIconW(std::ptr::null_mut(), wm::IDI_APPLICATION);
        }
        let tip = wide(if cfg!(debug_assertions) { "Claude overlay (dev)" } else { "Claude overlay" });
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

/// Takes the icon away (on quit), so no dead icon stays until the mouse passes over it.
pub fn remove() {
    let hwnd = HWND_TRAY.load(Ordering::SeqCst);
    if !hwnd.is_null() {
        unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd)) };
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_TRAY {
            match lp as u32 {
                wm::WM_LBUTTONUP => act(ID_CLICK),
                wm::WM_RBUTTONUP => menu(hwnd),
                _ => {}
            }
            return 0;
        }
        if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::SeqCst) {
            add_icon(hwnd);
            return 0;
        }
        wm::DefWindowProcW(hwnd, msg, wp, lp)
    }
}

unsafe fn menu(hwnd: HWND) {
    let Some((state, _)) = CTX.get() else { return };
    let (lang, hidden) = {
        let s = state.lock().unwrap();
        (s.settings.lang, s.user_hidden)
    };
    let t = crate::i18n::tr(lang);
    let toggle = match (lang, hidden) {
        (0, true) => "Prikaži overlay",
        (0, false) => "Sakrij overlay",
        (_, true) => "Show overlay",
        (_, false) => "Hide overlay",
    };
    unsafe {
        let m = wm::CreatePopupMenu();
        for (id, text) in [(ID_TOGGLE, toggle.to_string()), (ID_SETTINGS, t.settings.to_string())] {
            wm::AppendMenuW(m, wm::MF_STRING, id, wide(&text).as_ptr());
        }
        wm::AppendMenuW(m, wm::MF_SEPARATOR, 0, std::ptr::null());
        wm::AppendMenuW(m, wm::MF_STRING, ID_QUIT, wide(&t.quit).as_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        wm::GetCursorPos(&mut pt);
        // Without this the menu stays open when you click elsewhere.
        wm::SetForegroundWindow(hwnd);
        let id = wm::TrackPopupMenu(m, wm::TPM_RETURNCMD | wm::TPM_RIGHTBUTTON | wm::TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null());
        wm::PostMessageW(hwnd, wm::WM_NULL, 0, 0);
        wm::DestroyMenu(m);
        if id > 0 {
            act(id as usize);
        }
    }
}

fn act(id: usize) {
    let Some((state, weak)) = CTX.get() else { return };
    let st = state.clone();
    let _ = weak.upgrade_in_event_loop(move |app| match id {
        ID_CLICK => crate::on_hotkey(&app, &st),
        // The menu says "Hide" / "Show": do exactly that.
        ID_TOGGLE => {
            {
                let mut s = st.lock().unwrap();
                s.user_hidden = !s.user_hidden;
            }
            crate::refresh(&app, &st);
        }
        ID_SETTINGS => {
            {
                let mut s = st.lock().unwrap();
                s.user_hidden = false;
                s.settings.expanded = true;
                s.in_settings = true;
            }
            crate::refresh(&app, &st);
            crate::win::focus_self(&app);
        }
        ID_QUIT => {
            remove();
            let _ = slint::quit_event_loop();
        }
        _ => {}
    });
}

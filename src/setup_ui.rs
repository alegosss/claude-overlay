//! The setup window: welcome, options, progress, removal. The work itself is
//! in setup.rs; this runs it step by step on a worker thread.

use crate::setup::{self, Options, Step};
use crate::{SetupStep, SetupWindow};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub enum Start {
    Welcome,
    Uninstall,
}

/// What the window asks main to do once it closes.
#[derive(Clone, Copy, PartialEq)]
pub enum After {
    Nothing,
    OpenOverlay,
    DeleteInstallDir,
}

/// None = still looking; Some(None) = not found.
type Cli = Arc<Mutex<Option<Option<(PathBuf, String)>>>>;

fn note(lang: i32, raw: &str) -> String {
    let hr = lang == 0;
    match raw {
        "kept" => if hr { "Već imaš svoju statusnu liniju, nije mijenjana." } else { "You already have your own status line; left as it is." }.into(),
        "nocli" => if hr { "Claude Code nije pronađen." } else { "Claude Code was not found." }.into(),
        "test" => if hr { "Test: preskočeno." } else { "Test: skipped." }.into(),
        _ => raw.to_string(),
    }
}

pub fn run(start: Start) -> After {
    let w = SetupWindow::new().expect("setup window");
    let lang = crate::model::Settings::load().lang as i32;
    w.set_lang(lang);
    w.set_flag_hr(crate::flag(include_bytes!("../ui/img/hr.rgba")));
    w.set_flag_en(crate::flag(include_bytes!("../ui/img/en.rgba")));
    w.set_installed(setup::is_installed());
    w.set_running_installed(setup::running_installed());
    w.set_install_path(setup::install_dir().display().to_string().into());
    w.set_opt_autostart(true);
    w.set_opt_startmenu(true);
    w.set_opt_desktop(false);
    if matches!(start, Start::Uninstall) {
        w.set_page(3);
    }
    let after = Arc::new(Mutex::new(After::Nothing));

    // Look for Claude Code without holding up the window.
    let cli: Cli = Arc::new(Mutex::new(None));
    {
        let (weak, cli) = (w.as_weak(), cli.clone());
        std::thread::spawn(move || {
            let found = setup::find_claude();
            *cli.lock().unwrap() = Some(found.clone());
            let _ = weak.upgrade_in_event_loop(move |w| {
                w.set_cli_state(if found.is_some() { 1 } else { 2 });
                w.set_cli_version(found.map(|f| f.1).unwrap_or_default().into());
            });
        });
    }

    w.on_set_lang({
        let weak = w.as_weak();
        move |i| {
            let Some(w) = weak.upgrade() else { return };
            w.set_lang(i);
            // The overlay starts in the language chosen here.
            let mut s = crate::model::Settings::load();
            s.lang = i.clamp(0, 1) as u8;
            s.save();
        }
    });
    w.on_minimize({
        let weak = w.as_weak();
        move || {
            use slint::winit_030::WinitWindowAccessor;
            if let Some(w) = weak.upgrade() {
                w.window().with_winit_window(|ww| ww.set_minimized(true));
            }
        }
    });
    w.on_drag({
        let weak = w.as_weak();
        move || {
            use slint::winit_030::WinitWindowAccessor;
            if let Some(w) = weak.upgrade() {
                w.window().with_winit_window(|ww| {
                    let _ = ww.drag_window();
                });
            }
        }
    });
    w.on_close_window(|| {
        let _ = slint::quit_event_loop();
    });
    w.on_open_overlay({
        let after = after.clone();
        move || {
            *after.lock().unwrap() = After::OpenOverlay;
            let _ = slint::quit_event_loop();
        }
    });
    w.on_start_install({
        let (weak, cli) = (w.as_weak(), cli.clone());
        move || {
            let Some(w) = weak.upgrade() else { return };
            let o = options(&w);
            let steps = setup::install_steps(&o);
            begin(&w, &steps, false);
            let (weak, cli) = (weak.clone(), cli.clone());
            std::thread::spawn(move || {
                let cli = wait_cli(&cli);
                let mut failed = false;
                for (i, &step) in steps.iter().enumerate() {
                    // Plugin needs the program in place first.
                    if failed && step == Step::Plugin {
                        update(&weak, i, 4, String::new());
                        continue;
                    }
                    update(&weak, i, 1, String::new());
                    let r = setup::run_install(step, &o, cli.as_deref());
                    let off = matches!(step, Step::StartMenu) && !o.start_menu || matches!(step, Step::Desktop) && !o.desktop;
                    match r {
                        Ok(n) => update(&weak, i, if off { 4 } else { 2 }, if step == Step::Files { String::new() } else { n }),
                        Err(e) => {
                            failed = true;
                            update(&weak, i, 3, if cli.is_none() && step == Step::Plugin { "nocli".into() } else { e });
                        }
                    }
                }
                finish(&weak, failed);
            });
        }
    });
    w.on_start_uninstall({
        let (weak, cli, after) = (w.as_weak(), cli.clone(), after.clone());
        move || {
            let Some(w) = weak.upgrade() else { return };
            let o = options(&w);
            let steps = setup::uninstall_steps(&o);
            begin(&w, &steps, true);
            if setup::running_installed() {
                *after.lock().unwrap() = After::DeleteInstallDir;
            }
            let (weak, cli) = (weak.clone(), cli.clone());
            std::thread::spawn(move || {
                let cli = wait_cli(&cli);
                let mut failed = false;
                for (i, &step) in steps.iter().enumerate() {
                    update(&weak, i, 1, String::new());
                    match setup::run_uninstall(step, cli.as_deref()) {
                        Ok(n) => update(&weak, i, 2, n),
                        Err(e) => {
                            failed = true;
                            update(&weak, i, 3, e);
                        }
                    }
                }
                finish(&weak, failed);
            });
        }
    });

    center(&w);
    w.show().expect("show setup");
    // The native window exists once the event loop runs: round its corners then
    // (as the overlay does; at 0 ms the window may not be there yet).
    {
        let weak = w.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(60), move || {
            if let Some(w) = weak.upgrade() {
                round_corners(&w);
            }
        });
    }
    let _ = slint::run_event_loop();
    let _ = w.hide();
    let a = *after.lock().unwrap();
    a
}

fn options(w: &SetupWindow) -> Options {
    Options {
        status_line: w.get_opt_status(),
        autostart: w.get_opt_autostart(),
        start_menu: w.get_opt_startmenu(),
        desktop: w.get_opt_desktop(),
        remove_data: w.get_opt_remove_data(),
    }
}

fn wait_cli(cli: &Cli) -> Option<PathBuf> {
    loop {
        if let Some(found) = cli.lock().unwrap().clone() {
            return found.map(|f| f.0);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn begin(w: &SetupWindow, steps: &[Step], removing: bool) {
    let rows: Vec<SetupStep> = steps.iter().map(|s| SetupStep { id: s.id(), status: 0, note: Default::default() }).collect();
    w.set_steps(ModelRc::new(VecModel::from(rows)));
    w.set_removing(removing);
    w.set_finished(false);
    w.set_failed(false);
    w.set_page(2);
}

fn update(weak: &slint::Weak<SetupWindow>, i: usize, status: i32, raw: String) {
    let _ = weak.upgrade_in_event_loop(move |w| {
        let m = w.get_steps();
        if let Some(mut row) = m.row_data(i) {
            row.status = status;
            row.note = note(w.get_lang(), &raw).into();
            m.set_row_data(i, row);
        }
    });
}

fn finish(weak: &slint::Weak<SetupWindow>, failed: bool) {
    let _ = weak.upgrade_in_event_loop(move |w| {
        w.set_installed(setup::is_installed());
        w.set_failed(failed);
        w.set_finished(true);
    });
}

/// Middle of the primary screen's work area (set before showing, so it never jumps).
fn center(w: &SetupWindow) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) } == 0 {
        return;
    }
    let scale = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
    let (ww, wh) = ((w.get_width_px() * scale) as i32, (w.get_height_px() * scale) as i32);
    let x = r.left + ((r.right - r.left) - ww) / 2;
    let y = r.top + ((r.bottom - r.top) - wh).max(0) / 2;
    w.window().set_position(slint::PhysicalPosition::new(x, y));
}

fn round_corners(w: &SetupWindow) {
    use slint::winit_030::WinitWindowAccessor;
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    w.window().with_winit_window(|ww| {
        if let Ok(h) = ww.window_handle()
            && let RawWindowHandle::Win32(h) = h.as_raw()
        {
            use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
            use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos};
            let hwnd = h.hwnd.get() as _;
            let pref: i32 = DWMWCP_ROUND;
            unsafe {
                DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const i32 as *const _, 4);
                // Without a frame change Windows keeps the square corners it drew first.
                SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            }
        }
    });
}

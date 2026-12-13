# Working on Claude overlay

## How to work

- Accuracy beats agreement. Push back on wrong assumptions or bad ideas, say why, and give the better option.
- Never invent anything. If unsure, say so and name what you couldn't verify.
- Keep facts, assumptions and recommendations apart.
- Never claim something works or is done unless you verified it. Say what is untested.
- Prefer the shorter solution with less code when it is equally readable, correct and functional.
- Change only what the task needs. A bug you notice on the way is named to the user, not fixed silently, because fixing it changes behaviour.
- Ask before adding a dependency: every crate adds build time and exe size.
- Use skills when they fit the task (code review, audit, browser or desktop testing, docs).
- Reply in the user's language (usually Croatian). Code, comments and commit messages are in English.
- Commits are only in the user's name: no co-author or "generated with" lines.

## The project

An always-on-top Windows overlay for Claude Code sessions: Rust, Slint with the software renderer, one exe that also installs itself. The README lists the features.

It is meant to be light: about 20 MB of RAM and 0 % CPU when nothing happens. Keep work out of timers and `refresh()` while nothing changes, and avoid animations that redraw at the full frame rate.

| Path | What it holds |
|---|---|
| `src/main.rs` | Window wiring, `refresh()` and its `show_*` parts |
| `src/model.rs` | State, hook events, task lists |
| `src/settings.rs` | Saved settings and last known limits, the data folder |
| `src/server.rs` | Local HTTP server; `/dev/` test endpoints in debug builds |
| `src/rc.rs` | Remote Control and session titles (polling thread) |
| `src/tray.rs` | Notification area icon and menu |
| `src/win.rs` | Win32 calls (shared by the overlay, tray and setup) |
| `src/setup.rs`, `src/setup_ui.rs`, `ui/setup.slint` | The installer |
| `src/i18n.rs` | Croatian and English text |
| `ui/app.slint` | The overlay window: its properties, callbacks and screens |
| `ui/widgets.slint` | Theme and the shared UI components (buttons, rings, dots, settings rows) |
| `hook/` | The hook program, built and embedded by `build.rs` |
| `plugin/` | The Claude Code plugin files |
| `tools/` | Test and demo scripts |

Keep these as they are, because other programs and saved data depend on them: the plugin's hook command line, the hook's stdin/stdout JSON, `server.json`, the settings file fields (old settings files must still load), the `/dev/` endpoints the scripts use, and the command-line flags.

## Build and test

- `cargo build` builds a debug overlay with `/dev/` endpoints and its own data folder, `%APPDATA%\claude-overlay-dev`. `cargo clippy --all-targets` must stay at 0 warnings.
- Start `target\debug\claude-overlay.exe`, then run `bash tools/e2e.sh` (end-to-end tests), `bash tools/demo.sh` and `bash tools/demo-plan.sh open` (sample screens). From PowerShell use Git Bash (`C:\Program Files\Git\bin\bash.exe`); a plain `bash` there starts WSL.
- The user's own overlay runs from `%LOCALAPPDATA%\Programs\Claude Overlay` under the same process name. Stop only the debug copy you started, by its path under `target\debug`. A release build exits at once while the installed one runs (single-instance lock).
- UI changes: compare screenshots of the collapsed view, expanded list, a question, a permission, the task list and the settings before and after. `tools/snap.ps1 -Name` may catch the user's window, so pick the window by process id.
- Performance changes: measure the debug overlay's CPU time over a few 5 s windows before and after, with and without working sessions.
- Setup changes: test only with `CLAUDE_OVERLAY_INSTALL_DIR` and `CLAUDE_CONFIG_DIR` pointing at temporary folders.

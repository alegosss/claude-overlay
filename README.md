# Claude overlay

A small always-on-top window for Windows that shows every Claude Code session at a glance: the CLI, the VS Code extension and the Code tab in Claude Desktop. It answers Claude's questions, permission requests and end-of-turn suggestions, shows each session's task list, and shows your 5-hour and weekly limits.

It is light: Rust and Slint with software rendering, no browser and no Electron. It uses about 20 MB of RAM (4–5 MB private) and practically 0 % CPU when idle.

The app is in English and Croatian (*hrvatski*); switch in Settings.

![Expanded](screenshots/expanded.png) ![Task list](screenshots/tasks.png) ![Question](screenshots/question.png)

![Collapsed](screenshots/collapsed.png)

> Not affiliated with or endorsed by Anthropic. "Claude" and "Claude Code" are Anthropic's names; this is an independent community tool that works with them.

## Install

1. Download `claude-overlay.exe` from [Releases](https://github.com/alegosss/claude-overlay/releases) and run it.
2. A setup window opens: pick the language, choose the options, then **Install**.
3. In Claude Code sessions that are already open, type `/reload-plugins` (or restart them).

You need [Claude Code](https://claude.com/claude-code) (the `claude` command) and Windows 10 or 11. Limits need a Pro or Max plan.

The exe is not code-signed, so Windows SmartScreen may warn the first time: choose **More info → Run anyway**.

Setup:
1. copies the program to `%LOCALAPPDATA%\Programs\Claude Overlay` (you can delete the downloaded exe afterwards),
2. unpacks the plugin next to it (the hook program is built into the exe) and installs it with `claude plugin`,
3. sets the status line if you have none (it saves `settings.json.bak-overlay` first),
4. optionally: start with Windows, a Start menu shortcut and a desktop shortcut,
5. adds the overlay to Windows Settings › Apps, with Uninstall.

Running a newer downloaded exe updates the install. Repair and uninstall are in the overlay's settings (**Setup and uninstall**) and in Windows Settings › Apps. Uninstall puts Claude Code back as it was: it removes the plugin, the status line (only if it is ours), start with Windows, the shortcuts and the program.

## Features

**Sessions**
- Each session's state (working, waiting, done, error) and one line on what it is doing right now.
- How long a session has been working, and a "Stuck?" warning when it has been silent for a long time.
- A **Remote** badge for sessions with Remote Control on (VS Code, Desktop and terminal).
- The order stays put while sessions work; finished ones slide to the bottom. Right-click pins a session to the top.
- Hover a finished session to see Claude's last reply.
- Optionally name sessions by their title in the Claude app instead of the folder name.

**Task lists**
- When a session keeps a task list, its row shows the progress (2/5) and the step it is on.
- Click the row to see the whole list: done, running and waiting steps, as in Claude Code.
- Built from the tools Claude already uses (`update_plan` in Desktop, `TodoWrite` and `TaskCreate` / `TaskUpdate` in the CLI and VS Code), so it costs no usage.

**Answering**
- Questions (`AskUserQuestion`) with their options, "Other" and keys 1–4 / Enter.
- Permissions: Deny, Allow, Always allow (the rule Claude Code itself suggests).
- End-of-turn questions: the button box in the Claude desktop app, or a reply that simply ends with a question. Choices listed after a colon ("…: 1, 2 or 3?") become options, otherwise Yes / No, always with Other.
- Above a question: Claude's text just before it, for context.
- "Open session" brings the app up and keeps the question in the overlay; "Answer in Claude" hands it back to Claude's own dialog.

**Limits**
- Rings for the 5-hour and weekly limits, coloured from green to dark red.
- Time until reset (counting seconds in the last minute) and an estimate such as "full in ~40 min".
- Warnings at 80 % and 90 %.

**Other**
- Collapsed view with the most important session or every active one. Double-click to expand or collapse.
- An icon in the notification area: click to show or hide, right-click for Settings and Quit.
- Settings › Performance: the animation frame rate (60 / 30 / 15), or no animations at all.
- Notifications: the overlay's edge glows (plus a sound) when a session asks, finishes, or a limit passes a threshold.
- Shortcut Ctrl+Alt+C (or Ctrl+Shift+Space) to show / hide; when a question waits, it focuses it.
- Hides during full-screen games and video, starts with Windows, can be moved freely.
- Dark and light theme, opacity with background blur (acrylic), width and size 100/115/130 %, click-through (hold Ctrl to click).

Everything is switched on and tuned in Settings (the gear).

## Parts

| Part | What it does |
|---|---|
| `claude-overlay.exe` | The window and the setup. Listens on `127.0.0.1` only, with a token from `%APPDATA%\claude-overlay\server.json`. |
| `claude-overlay-hook.exe` (`hook/`) | A tiny program (~350 KB) Claude Code runs for each hook. It sends the event to the window and, for questions, permissions and suggestions, waits for your answer. If the window isn't running it exits at once and Claude carries on as usual. Built into `claude-overlay.exe`. |
| `plugin/` | The Claude Code plugin: hooks (`hooks/hooks.json`) and a module (`hooks/limits.ts`) for limits, Remote Control and session start. Also built into the exe. |
| `claude-overlay-hook.exe statusline` | The status line command (CLI): forwards the limits and prints a short line. |

## Build from source

```powershell
cargo build --release
.\target\release\claude-overlay.exe
```

`build.rs` first builds the hook program (separately, in its own folder) and embeds it in `claude-overlay.exe`, together with the icon (`assets/icon.ico`, which needs `windres` from MSYS2 / MinGW). Run from outside the install folder, the release exe opens setup; `--no-setup` skips it, `--setup` and `--uninstall` open it. `install.ps1` does the same: build, then open setup.

## How it works

- **Status:** the hooks `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification`, `Stop`, `StopFailure`, `SessionEnd`. The line on what a session is doing comes from the tool's description, so it costs no usage.
- **Questions:** `PreToolUse` for `AskUserQuestion` returns `allow` with `updatedInput.answers`.
- **Permissions:** `PermissionRequest` returns `allow` or `deny`.
- **End-of-turn questions:** the overlay remembers the question from the desktop tool `wrap_up`, or takes the last line of the reply when it ends with "?"; when the session stops, the `Stop` hook waits for the answer and gives it back to Claude (`decision: block`), so Claude carries on.
- **Background work:** a `Stop` with unfinished `background_tasks` (a shell command, a subagent) keeps the session as working; a standing `MCP task` watch and tasks that already ended do not.
- **Timeout:** with no answer in time (2, 5 or 10 min) the question goes back to Claude's normal dialog.
- **Limits:** the module listens to `session.measure` in each session and forwards `five_hour` and `seven_day`. An older, lower figure for the same window (from an idle session) is ignored. The last value is kept in `limits.json`.
- **Remote Control and titles:** the overlay reads `~\.claude\sessions\<pid>.json` (`bridgeSessionId`, `name`) and the Claude desktop app's session files (`remoteControlUserEnabled`, `title`).
- **Log:** create an empty file `%APPDATA%\claude-overlay\debug.flag` and the overlay writes every event to `debug.log`.

## Development

```bash
cargo build                 # the debug build has /dev/ endpoints for tests and its own data folder (claude-overlay-dev)
./target/debug/claude-overlay.exe &
bash tools/demo.sh          # sample sessions
bash tools/demo-plan.sh     # sample task lists
bash tools/e2e.sh           # end-to-end tests (questions, permissions, timeouts)
powershell -File tools/snap.ps1 -Name claude-overlay   # screenshot of the window
python tools/make_icon.py   # redraw assets/icon.ico
```

Setup without touching your real install: `CLAUDE_OVERLAY_INSTALL_DIR` changes the install folder (the Run entry, shortcuts and Settings › Apps are then left alone), and Claude Code's own `CLAUDE_CONFIG_DIR` changes `~/.claude`:

```bash
CLAUDE_OVERLAY_INSTALL_DIR="C:\\tmp\\co" CLAUDE_CONFIG_DIR="C:\\tmp\\claude" ./target/debug/claude-overlay.exe --setup
```

## FAQ

**Windows says "Windows protected your PC".**
The exe is not code-signed, so SmartScreen warns the first time. Choose **More info → Run anyway**. The SHA-256 of each release file is in the release notes.

**Do I need a Pro or Max plan?**
Only for the limit rings: Claude Code reports the 5-hour and weekly limits for those plans. Sessions, task lists, questions and permissions work without them.

**The limit rings show "–".**
They fill in once a session with the plugin loaded reports usage. After installing, type `/reload-plugins` in open sessions (or restart them).

**Questions or permissions don't show up in the overlay.**
Check that the overlay is running, that **Answer questions and permissions in the overlay** is on in Settings, and that the session loaded the plugin (`/reload-plugins`). If the overlay isn't running, Claude Code asks in its own window as usual.

**A session waits after its reply ends with a question.**
That is the end-of-turn question waiting for your answer in the overlay. Answer it there, press **Answer in Claude**, or wait for the timeout (2, 5 or 10 min). To switch it off, turn off **Claude's end-of-turn suggestions too** in Settings.

**Does it send anything over the internet?**
No. The overlay listens only on `127.0.0.1`, with a random token kept in `%APPDATA%\claude-overlay\server.json`, and the hook program only talks to it there.

**Does it slow Claude Code down?**
The hook starts for each event and exits within a fraction of a second; if the overlay isn't running it exits at once.

**How much CPU does it use?**
Practically none while nothing happens. While a session works, the spinners and pulsing dots cost a little; lower **Animation FPS** or turn on **No animations** in Settings › Performance.

**How do I uninstall it?**
Windows Settings › Apps › Claude overlay › Uninstall, or **Setup and uninstall** in the overlay's settings. It removes the plugin, its status line, start with Windows, the shortcuts and the program.

**Where are its settings?**
`%APPDATA%\claude-overlay` (`settings.json`, `limits.json`).

**Something is wrong. How do I report it?**
Open an issue on [GitHub](https://github.com/alegosss/claude-overlay/issues). A log helps: create an empty file `%APPDATA%\claude-overlay\debug.flag`, reproduce the problem, and attach `debug.log` from the same folder (it lists events, not your conversations).

## License

[GPL-3.0](LICENSE). The Claude symbol in the icon is from Wikimedia Commons (public domain).

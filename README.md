# Claude overlay

Mali prozor uvijek na vrhu (Windows 11). Pokazuje sve Claude Code sesije (CLI, VS Code ekstenzija, Code tab u Claude Desktopu), odgovara na Claudeova pitanja i zahtjeve za dopuštenje te prikazuje 5-satni i tjedni limit.
*A small always-on-top window for Windows 11 that shows every Claude Code session, answers Claude's questions and permission requests, and shows the 5-hour and weekly limits. Croatian and English, switchable in Settings.*

## Dijelovi

| Dio | Što radi |
|---|---|
| `claude-overlay.exe` | Prozor (Rust + Slint, softversko crtanje, bez preglednika). Sluša samo na `127.0.0.1`, s tokenom iz `%APPDATA%\claude-overlay\server.json`. |
| `claude-overlay-hook.exe` | Mali program (~340 KB) koji Claude Code pokreće za svaki hook. Šalje događaj prozoru, a kod pitanja i dopuštenja čeka tvoj odgovor. Ako prozor ne radi, odmah izlazi i Claude radi kao inače. |
| `plugin/` | Claude Code plugin: hookovi (`hooks/hooks.json`) i modul za limite (`hooks/limits.ts`). Ovdje stoje i oba `.exe` programa. |
| `claude-overlay-hook.exe statusline` | Naredba za statusnu liniju: šalje 5-satni i tjedni limit. |

## Izrada i instalacija

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

`install.ps1`:
1. kopira hook u `plugin\bin`,
2. dodaje ovu mapu kao lokalni marketplace i instalira plugin `claude-overlay`,
3. postavlja statusnu liniju ako je još nemaš (prije toga sprema kopiju `settings.json.bak-overlay`),
4. dodaje prečac u Startup i pokreće overlay.

Nakon instalacije ponovno pokreni otvorene Claude Code sesije i VS Code prozore da učitaju plugin.

Uklanjanje: `claude plugin uninstall claude-overlay@claude-overlay`, obriši `statusLine` iz `~/.claude/settings.json` i prečac `Claude overlay` iz mape Startup.

## Kako radi

- **Status:** hookovi `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification`, `Stop`, `StopFailure`, `SessionEnd`. Rečenica o tome što sesija trenutno radi dolazi iz opisa alata, pa ne troši limit.
- **Pitanja:** `PreToolUse` za `AskUserQuestion` vraća `allow` s `updatedInput.answers`.
- **Dopuštenja:** `PermissionRequest` vraća `allow` ili `deny`. „Uvijek dopusti“ šalje pravilo koje predlaže sam Claude Code (`permission_suggestions`).
- **Rok:** ako ne odgovoriš na vrijeme (2, 5 ili 10 min, bira se u postavkama), pitanje se vraća u Claudeov normalni dijalog. Isto vrijedi za gumb „Otvori sesiju“ i kad je odgovaranje iz overlaya isključeno.
- **Limiti:** modul `plugin/hooks/limits.ts` sluša događaj `session.measure`, koji Claude Code šalje u svakoj sesiji (CLI, VS Code i Desktop), i prosljeđuje `five_hour` i `seven_day`. Statusna linija je rezervni izvor, jer je VS Code i Desktop ne pokreću. Radi samo uz Pro ili Max pretplatu. Zadnja vrijednost čuva se u `limits.json`.
- **Zapisnik za otklanjanje grešaka:** napravi praznu datoteku `%APPDATA%\claude-overlay\debug.flag`, pa overlay svaki događaj zapisuje u `debug.log`.

## Razvoj

```bash
cargo build                 # debug build ima /dev/ endpointe za testove
./target/debug/claude-overlay.exe &
bash tools/demo.sh          # primjeri sesija
bash tools/e2e.sh           # testovi od kraja do kraja (pitanja, dopuštenja, rokovi)
```

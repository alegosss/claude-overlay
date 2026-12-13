# Claude overlay

Mali prozor uvijek na vrhu (Windows 11). Pokazuje sve Claude Code sesije (CLI, VS Code ekstenzija, Code tab u Claude Desktopu), odgovara na Claudeova pitanja, zahtjeve za dopuštenje i prijedloge s kraja odgovora te prikazuje 5-satni i tjedni limit.
*A small always-on-top window for Windows 11 that shows every Claude Code session, answers Claude's questions, permission requests and end-of-turn suggestions, and shows the 5-hour and weekly limits. Croatian and English, switchable in Settings.*

Lagan je: Rust + Slint sa softverskim crtanjem, bez preglednika i bez Electrona. Troši oko 20 MB RAM-a (4–5 MB privatno) i praktički 0 % procesora dok miruje.

![Smanjeno](screenshots/smanjeno.png) ![Prošireno](screenshots/prosireno.png)

## Što zna

**Sesije**
- Stanje svake sesije (radi, čeka, gotovo, greška) i jedna rečenica o tome što upravo radi.
- Koliko dugo sesija radi i upozorenje „Zapela?“ kad dugo ništa ne javlja.
- Oznaka **Remote** za sesije s uključenim Remote Controlom (VS Code, Desktop i terminal).
- Redoslijed se ne mijenja dok rade; gotove sesije kliznu na dno. Desni klik prikvači sesiju na vrh.
- Kad je miš iznad gotove sesije, prikaže se Claudeov zadnji odgovor.
- Klik na sesiju otvara njezinu aplikaciju, a ako njezino pitanje čeka u overlayu, otvara to pitanje.

**Odgovaranje**
- Pitanja (`AskUserQuestion`) s opcijama, „Drugo“ i tipkama 1–4 / Enter.
- Dopuštenja: Odbij, Dopusti, Uvijek dopusti (pravilo koje predlaže sam Claude Code).
- Prijedlozi s kraja odgovora (okvir s gumbima u Claude desktop aplikaciji).
- Iznad pitanja stoji kontekst: Claudeov tekst prije pitanja.
- „Otvori sesiju“ otvara aplikaciju, a pitanje ostaje u overlayu (gumb „Odgovori“ u popisu). „Odgovori u Claudeu“ ga vraća Claudeovu prozoru.

**Limiti**
- Kružići za 5-satni i tjedni limit; boja ide od zelene do tamnocrvene.
- Vrijeme do resetiranja (u zadnjoj minuti odbrojava sekunde) i procjena „pun za ~40 min“.
- Upozorenje na 80 % i 90 %, s X za zatvaranje.

**Ostalo**
- Smanjeni prikaz s jednom ili svim aktivnim sesijama; strelice se okreću u donjim kutovima.
- Obavijest: rub overlaya zasvijetli (i zvuk) kad sesija pita, završi ili limit prijeđe granicu.
- Prečac Ctrl+Alt+C (ili Ctrl+Shift+Space) za prikaži/sakrij; kad čeka pitanje, fokusira ga.
- Skrivanje kod igre ili videa preko cijelog ekrana, pokretanje s Windowsom, slobodno pomicanje mišem.
- Tamna i svijetla tema, neprozirnost s zamućenjem pozadine (akril), širina i veličina 100/115/130 %, klikanje kroz overlay (Ctrl za klik).

Sve se uključuje i podešava u Postavkama (zupčanik).

## Instalacija

1. Preuzmi `claude-overlay.exe` (GitHub Releases) i pokreni ga.
2. Otvori se prozor za postavljanje: odaberi jezik, pa što da napravi, pa **Instaliraj**.
3. U otvorenim Claude Code sesijama upiši `/reload-plugins` (ili ih ponovno pokreni).

*Download `claude-overlay.exe`, run it and follow the setup window; then type `/reload-plugins` in open Claude Code sessions.*

Treba ti [Claude Code](https://claude.com/claude-code) (naredba `claude`), Windows 10 ili 11 i Pro ili Max pretplata za limite.

Postavljanje:
1. kopira program u `%LOCALAPPDATA%\Programs\Claude Overlay` (preuzeti exe zatim možeš obrisati),
2. raspakira plugin pored njega (hook program je ugrađen u exe) i instalira ga naredbom `claude plugin`,
3. postavlja statusnu liniju ako je još nemaš (prije toga sprema kopiju `settings.json.bak-overlay`),
4. po izboru: pokretanje s Windowsom, prečac u izborniku Start i na radnoj površini,
5. upisuje overlay u Postavke sustava > Aplikacije, s opcijom deinstalacije.

Ponovno pokretanje preuzetog exe-a ažurira instalaciju. Popravak i uklanjanje su i u postavkama overlaya (**Postavljanje i uklanjanje**) i u Postavkama sustava > Aplikacije. Uklanjanje vraća Claude Code kakav je bio: briše plugin, statusnu liniju (samo ako je naša), pokretanje s Windowsom, prečace i program.

## Dijelovi

| Dio | Što radi |
|---|---|
| `claude-overlay.exe` | Prozor i postavljanje. Sluša samo na `127.0.0.1`, s tokenom iz `%APPDATA%\claude-overlay\server.json`. |
| `claude-overlay-hook.exe` (`hook/`) | Mali program (~350 KB) koji Claude Code pokreće za svaki hook. Šalje događaj prozoru, a kod pitanja, dopuštenja i prijedloga čeka tvoj odgovor. Ako prozor ne radi, odmah izlazi i Claude radi kao inače. Ugrađen je u `claude-overlay.exe`. |
| `plugin/` | Claude Code plugin: hookovi (`hooks/hooks.json`) i modul (`hooks/limits.ts`) za limite, Remote Control i prijavu sesije. Također ugrađen u exe. |
| `claude-overlay-hook.exe statusline` | Naredba za statusnu liniju (CLI): šalje limite i ispisuje kratak redak. |

## Izrada iz izvornog koda

```powershell
cargo build --release
.\target\release\claude-overlay.exe
```

`build.rs` prvo izgradi hook program (zasebno, u svojoj mapi) i ugradi ga u `claude-overlay.exe`, zajedno s ikonom (`assets/icon.ico`, treba `windres` iz MSYS2/MinGW). Pokrenut izvan instalacijske mape, release exe otvara postavljanje; `--no-setup` ga preskače, `--setup` i `--uninstall` ga otvaraju. `install.ps1` radi isto: izgradi pa pokrene postavljanje.

## Kako radi

- **Status:** hookovi `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification`, `Stop`, `StopFailure`, `SessionEnd`. Rečenica o tome što sesija radi dolazi iz opisa alata, pa ne troši limit.
- **Pitanja:** `PreToolUse` za `AskUserQuestion` vraća `allow` s `updatedInput.answers`.
- **Dopuštenja:** `PermissionRequest` vraća `allow` ili `deny`.
- **Prijedlozi s kraja odgovora:** overlay pamti pitanje iz desktop alata `wrap_up`; kad sesija stane, `Stop` hook čeka odgovor i vraća ga Claudeu (`decision: block`), pa Claude nastavi.
- **Rok:** bez odgovora na vrijeme (2, 5 ili 10 min) pitanje se vraća u Claudeov normalni dijalog.
- **Limiti:** modul sluša `session.measure` u svakoj sesiji i prosljeđuje `five_hour` i `seven_day`. Starija, niža brojka iz istog razdoblja (iz mirne sesije) se zanemaruje. Zadnja vrijednost čuva se u `limits.json`. Radi uz Pro ili Max pretplatu.
- **Remote Control:** overlay čita `~\.claude\sessions\<pid>.json` (`bridgeSessionId`) i datoteke sesija Claude desktop aplikacije (`remoteControlUserEnabled`).
- **Zapisnik:** napravi praznu datoteku `%APPDATA%\claude-overlay\debug.flag`, pa overlay svaki događaj zapisuje u `debug.log`.

## Razvoj

```bash
cargo build                 # debug build ima /dev/ endpointe za testove i svoju mapu podataka (claude-overlay-dev)
./target/debug/claude-overlay.exe &
bash tools/demo.sh          # primjeri sesija
bash tools/e2e.sh           # testovi od kraja do kraja (pitanja, dopuštenja, rokovi)
powershell -File tools/snap.ps1 -Name claude-overlay   # snimka prozora
```

Postavljanje bez diranja prave instalacije: `CLAUDE_OVERLAY_INSTALL_DIR` mijenja instalacijsku mapu (tada se ne diraju ni Run zapis, prečaci ni Postavke > Aplikacije), a `CLAUDE_CONFIG_DIR` (Claude Codeova) mijenja `~/.claude`:

```bash
CLAUDE_OVERLAY_INSTALL_DIR="C:\\tmp\\co" CLAUDE_CONFIG_DIR="C:\\tmp\\claude" ./target/debug/claude-overlay.exe --setup
```

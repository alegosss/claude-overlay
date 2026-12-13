#!/usr/bin/env bash
# Sessions with task lists, for trying the task list view on a running DEBUG overlay.
# Usage: bash tools/demo-plan.sh [open]   (open = also open the first session's list)
H=./target/debug/claude-overlay-hook.exe
send() { echo "$2" | CLAUDE_CODE_ENTRYPOINT=$1 $H > /dev/null; }

# Desktop: update_plan with items, then advance
send claude-desktop '{"session_id":"p1","hook_event_name":"UserPromptSubmit","cwd":"C:\\p\\claude-overlay","prompt":"x"}'
send claude-desktop '{"session_id":"p1","hook_event_name":"PreToolUse","cwd":"C:\\p\\claude-overlay","tool_name":"mcp__ccd_turn__update_plan","tool_input":{"intro":"Prvo radim vizualnu ideju za popis zadataka, a onda popravljam tekst kod opcije Drugo.","scope":"continuation","items":[{"content":"Provjeriti odakle overlay može dobiti popis","status":"in_progress"},{"content":"Napraviti artifact s vizualnom idejom","status":"pending"},{"content":"Popraviti prelijevanje teksta kod Drugo","status":"pending"},{"content":"Build i provjera popravka","status":"pending"},{"content":"Kopirati exe na Desktop","status":"pending"}]}}'
send claude-desktop '{"session_id":"p1","hook_event_name":"PreToolUse","cwd":"C:\\p\\claude-overlay","tool_name":"mcp__ccd_turn__update_plan","tool_input":{"advance":true}}'
send claude-desktop '{"session_id":"p1","hook_event_name":"PreToolUse","cwd":"C:\\p\\claude-overlay","tool_name":"mcp__ccd_turn__update_plan","tool_input":{"done":[2],"start":3}}'
send claude-desktop '{"session_id":"p1","hook_event_name":"PreToolUse","cwd":"C:\\p\\claude-overlay","tool_name":"Bash","tool_input":{"command":"cargo build","description":"Build the debug overlay"}}'

# CLI: TodoWrite
send cli '{"session_id":"p2","hook_event_name":"UserPromptSubmit","cwd":"C:\\p\\school-escape","prompt":"x"}'
send cli '{"session_id":"p2","hook_event_name":"PreToolUse","cwd":"C:\\p\\school-escape","tool_name":"TodoWrite","tool_input":{"todos":[{"content":"Napisati testove za razinu 3","status":"completed","activeForm":"Pišem testove"},{"content":"Pokrenuti testove","status":"in_progress","activeForm":"Pokrećem testove"},{"content":"Popraviti neuspjele","status":"pending","activeForm":"Popravljam"},{"content":"Ažurirati README","status":"pending","activeForm":"Ažuriram README"}]}}'

# VS Code: TaskCreate / TaskUpdate, then the turn ends
send claude-vscode '{"session_id":"p3","hook_event_name":"UserPromptSubmit","cwd":"C:\\p\\api","prompt":"x"}'
for t in "Dodati endpoint /users" "Napisati migraciju" "Testirati"; do
  send claude-vscode "{\"session_id\":\"p3\",\"hook_event_name\":\"PreToolUse\",\"cwd\":\"C:\\\\p\\\\api\",\"tool_name\":\"TaskCreate\",\"tool_input\":{\"subject\":\"$t\",\"description\":\"\"}}"
done
send claude-vscode '{"session_id":"p3","hook_event_name":"PreToolUse","cwd":"C:\\p\\api","tool_name":"TaskUpdate","tool_input":{"taskId":"1","status":"completed"}}'
send claude-vscode '{"session_id":"p3","hook_event_name":"PreToolUse","cwd":"C:\\p\\api","tool_name":"TaskUpdate","tool_input":{"taskId":"2","status":"completed"}}'
send claude-vscode '{"session_id":"p3","hook_event_name":"PreToolUse","cwd":"C:\\p\\api","tool_name":"TaskUpdate","tool_input":{"taskId":"3","status":"in_progress"}}'
send claude-vscode '{"session_id":"p3","hook_event_name":"Stop","cwd":"C:\\p\\api","last_assistant_message":"Gotovo: endpoint, migracija i testovi."}'

if [ "${1:-}" = open ]; then
  CFG="$APPDATA/claude-overlay-dev/server.json"
  PORT=$(sed 's/.*"port":\([0-9]*\).*/\1/' "$CFG"); TOKEN=$(sed 's/.*"token":"\([^"]*\)".*/\1/' "$CFG")
  curl -s -X POST -H "X-Token: $TOKEN" "http://127.0.0.1:$PORT/dev/plan/p1" > /dev/null
fi

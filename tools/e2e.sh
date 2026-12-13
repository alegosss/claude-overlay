#!/usr/bin/env bash
# End-to-end test against a running DEBUG overlay (uses the /dev/ endpoints).
# Usage: bash tools/e2e.sh   (from the project folder, overlay already running)
set -u
H=./target/debug/claude-overlay-hook.exe
CFG="$APPDATA/claude-overlay-dev/server.json"
PORT=$(sed 's/.*"port":\([0-9]*\).*/\1/' "$CFG")
TOKEN=$(sed 's/.*"token":"\([^"]*\)".*/\1/' "$CFG")
dev() { printf '%s' "${2:-}" > "$TEMP/dev_body.txt"; curl -s -X POST -H "X-Token: $TOKEN" --data-binary @"$TEMP/dev_body.txt" "http://127.0.0.1:$PORT/dev/$1" >/dev/null; }
fail=0
check() { if echo "$2" | grep -q "$3"; then echo "PASS $1"; else echo "FAIL $1: $2"; fail=1; fi; }

# 1. Single question, option 2
Q='{"session_id":"t1","hook_event_name":"PreToolUse","cwd":"C:\\p\\skolski-most","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Koju bazu?","header":"Baza","multiSelect":false,"options":[{"label":"PostgreSQL","description":"a"},{"label":"SQLite","description":"b"},{"label":"Firebase","description":"c"}]}]}}'
(echo "$Q" | CLAUDE_CODE_ENTRYPOINT=claude-vscode timeout 20 $H > "$TEMP/e1.json") & P=$!
sleep 1; dev pick/1; dev send; wait $P
check "question answer" "$(cat "$TEMP/e1.json")" '"answers":{"Koju bazu?":"SQLite"}'
check "question allow" "$(cat "$TEMP/e1.json")" '"permissionDecision":"allow"'
check "question keeps input" "$(cat "$TEMP/e1.json")" '"questions":\['

# 2. "Other" free text
(echo "$Q" | timeout 20 $H > "$TEMP/e2.json") & P=$!
sleep 1; dev other "MySQL na školskom serveru"; dev send; wait $P
check "other text" "$(cat "$TEMP/e2.json")" '"Koju bazu?":"MySQL na školskom serveru"'

# 3. Two questions, the second multi-select
Q2='{"session_id":"t1","hook_event_name":"PreToolUse","cwd":"C:\\p\\skolski-most","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"A?","header":"A","multiSelect":false,"options":[{"label":"a1","description":""},{"label":"a2","description":""}]},{"question":"B?","header":"B","multiSelect":true,"options":[{"label":"b1","description":""},{"label":"b2","description":""},{"label":"b3","description":""}]}]}}'
(echo "$Q2" | timeout 20 $H > "$TEMP/e3.json") & P=$!
sleep 1; dev pick/0; dev send; dev pick/0; dev pick/2; dev send; wait $P
check "multi question" "$(cat "$TEMP/e3.json")" '"A?":"a1","B?":"b1, b3"'

# 4. Permission: allow always with Claude's suggestion
PR='{"session_id":"t2","hook_event_name":"PermissionRequest","cwd":"C:\\p\\school-escape","tool_name":"Bash","tool_input":{"command":"npm install -D vitest","description":"Instalira testni okvir"},"permission_suggestions":[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"npm install:*"}],"behavior":"allow","destination":"localSettings"}]}'
(echo "$PR" | CLAUDE_CODE_ENTRYPOINT=claude-desktop timeout 20 $H > "$TEMP/e4.json") & P=$!
sleep 1; dev always; wait $P
# Key order in the JSON is not fixed, so check the parts one by one.
check "permission always" "$(cat "$TEMP/e4.json")" '"behavior":"allow","updatedPermissions":\['
check "permission always rule" "$(cat "$TEMP/e4.json")" '"destination":"localSettings"'

# 5. Permission: deny
(echo "$PR" | timeout 20 $H > "$TEMP/e5.json") & P=$!
sleep 1; dev deny; wait $P
check "permission deny" "$(cat "$TEMP/e5.json")" '"behavior":"deny"'

# 6. Hand back to Claude ("Open session"): no output
(echo "$PR" | timeout 20 $H > "$TEMP/e6.json") & P=$!
sleep 1; dev back; wait $P
check "hand back" "[$(cat "$TEMP/e6.json")]" '^\[\]$'

# 7. Answering switched off: hook returns at once with no output
dev settings/closed '{"lang":0,"theme":0,"corner":1,"answer":false,"wait":1,"sound":false,"expanded":true}'
START=$(date +%s%N); OUT=$(echo "$PR" | $H); END=$(date +%s%N)
check "answer off: no output" "[$OUT]" '^\[\]$'
echo "     answer-off hook time: $(( (END-START)/1000000 )) ms"
dev settings/closed '{"lang":0,"theme":0,"corner":1,"answer":true,"wait":1,"sound":false,"expanded":true}'

# 8. Plain event latency
START=$(date +%s%N)
echo '{"session_id":"t3","hook_event_name":"PreToolUse","cwd":"C:\\p\\x","tool_name":"Read","tool_input":{"file_path":"C:\\p\\x\\a.rs"}}' | $H
END=$(date +%s%N)
echo "     plain event hook time: $(( (END-START)/1000000 )) ms"

exit $fail

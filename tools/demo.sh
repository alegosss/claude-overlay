#!/usr/bin/env bash
# Fills a running overlay with sample sessions and limits (for a quick look).
# Usage: bash tools/demo.sh   (debug overlay; debug data lives in %APPDATA%\claude-overlay-dev)
H=./target/debug/claude-overlay-hook.exe
send() { CLAUDE_CODE_ENTRYPOINT=$1 $H <<< "$2"; }
send claude-vscode '{"session_id":"d1","hook_event_name":"PreToolUse","cwd":"C:\\p\\skolski-most","tool_name":"Edit","tool_input":{"file_path":"C:\\p\\skolski-most\\src\\Login.tsx"}}'
send claude-desktop '{"session_id":"d2","hook_event_name":"PreToolUse","cwd":"C:\\p\\school-escape","tool_name":"Bash","tool_input":{"command":"npm test","description":"Pokreće testove za razinu 3"}}'
send cli '{"session_id":"d3","hook_event_name":"Stop","cwd":"C:\\p\\Claude Editing","last_assistant_message":"## Gotovo\nZavršio sam montažu reela, 4 datoteke promijenjene."}'
send claude-vscode '{"session_id":"d4","hook_event_name":"StopFailure","cwd":"C:\\p\\api","error":"server_error","error_details":"Overloaded"}'
now=$(date +%s)
$H statusline <<< '{"session_id":"d1","rate_limits":{"five_hour":{"used_percentage":42,"resets_at":'$((now+7980))'},"seven_day":{"used_percentage":68.4,"resets_at":'$((now+300000))'}},"model":{"display_name":"Opus"}}' >/dev/null

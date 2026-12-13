#!/usr/bin/env bash
# English sample sessions, task lists and limits for README screenshots.
# Usage: bash tools/demo-en.sh   (running DEBUG overlay with English selected)
H=./target/debug/claude-overlay-hook.exe
send() { CLAUDE_CODE_ENTRYPOINT=$1 $H <<< "$2" > /dev/null; }

# VS Code: editing a file
send claude-vscode '{"session_id":"e1","hook_event_name":"UserPromptSubmit","cwd":"C:\\dev\\weather-app","prompt":"x"}'
send claude-vscode '{"session_id":"e1","hook_event_name":"PreToolUse","cwd":"C:\\dev\\weather-app","tool_name":"Edit","tool_input":{"file_path":"C:\\dev\\weather-app\\src\\Forecast.tsx"}}'

# Desktop: working through a task list
send claude-desktop '{"session_id":"e2","hook_event_name":"UserPromptSubmit","cwd":"C:\\dev\\shop-api","prompt":"x"}'
send claude-desktop '{"session_id":"e2","hook_event_name":"PreToolUse","cwd":"C:\\dev\\shop-api","tool_name":"mcp__ccd_turn__update_plan","tool_input":{"intro":"Adding order refunds: API first, then tests and docs.","items":[{"content":"Read the order and payment models","status":"completed"},{"content":"Add the POST /orders/:id/refund endpoint","status":"completed"},{"content":"Write integration tests for refunds","status":"in_progress"},{"content":"Update the API docs","status":"pending"},{"content":"Run the full test suite","status":"pending"}]}}'
send claude-desktop '{"session_id":"e2","hook_event_name":"PreToolUse","cwd":"C:\\dev\\shop-api","tool_name":"Bash","tool_input":{"command":"npm test -- refunds","description":"Run the refund tests"}}'

# CLI: finished
send cli '{"session_id":"e3","hook_event_name":"UserPromptSubmit","cwd":"C:\\dev\\landing-page","prompt":"x"}'
send cli '{"session_id":"e3","hook_event_name":"Stop","cwd":"C:\\dev\\landing-page","last_assistant_message":"## Done\nThe hero section is responsive now; 3 files changed."}'

# VS Code: an error
send claude-vscode '{"session_id":"e4","hook_event_name":"StopFailure","cwd":"C:\\dev\\data-pipeline","error":"server_error","error_details":"Overloaded"}'

now=$(date +%s)
$H statusline <<< '{"session_id":"e1","rate_limits":{"five_hour":{"used_percentage":42,"resets_at":'$((now+7980))'},"seven_day":{"used_percentage":68.4,"resets_at":'$((now+300000))'}},"model":{"display_name":"Opus"}}' >/dev/null

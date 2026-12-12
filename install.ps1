# Installs Claude overlay for the current user.
#  1. copies the hook program into the plugin folder
#  2. adds this folder as a local plugin marketplace and installs the plugin
#     (Claude Code CLI, the VS Code extension and the Desktop Code tab all read it)
#  3. sets the status line command (for the 5-hour / weekly limits) if you have none
#  4. starts the overlay with Windows (Run entry) and starts it now
# Run from the project folder after `cargo build --release`:
#   powershell -ExecutionPolicy Bypass -File install.ps1
param([switch]$NoStartup, [switch]$NoStatusLine)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$rel = Join-Path $root 'target\release'
$hook = Join-Path $rel 'claude-overlay-hook.exe'
$app = Join-Path $rel 'claude-overlay.exe'
if (-not (Test-Path $hook) -or -not (Test-Path $app)) { throw "Build first: cargo build --release" }

# 1. hook program next to the plugin
$binDir = Join-Path $root 'plugin\bin'
New-Item -ItemType Directory -Force $binDir | Out-Null
Copy-Item $hook $binDir -Force
Copy-Item $app $binDir -Force
$app = Join-Path $binDir 'claude-overlay.exe'
Write-Host "Hook copied to $binDir"

# 2. plugin
$claude = (Get-Command claude -ErrorAction SilentlyContinue).Source
if (-not $claude) { throw "Claude Code CLI (claude) not found on PATH" }
& $claude plugin marketplace add $root
& $claude plugin install claude-overlay@claude-overlay

# 3. status line (only if none is set)
if (-not $NoStatusLine) {
    $settingsPath = Join-Path $env:USERPROFILE '.claude\settings.json'
    $json = if (Test-Path $settingsPath) { Get-Content $settingsPath -Raw | ConvertFrom-Json } else { [pscustomobject]@{} }
    if ($null -eq $json.statusLine) {
        Copy-Item $settingsPath "$settingsPath.bak-overlay" -ErrorAction SilentlyContinue
        $cmd = '"' + ((Join-Path $binDir 'claude-overlay-hook.exe') -replace '\\', '/') + '" statusline'
        $json | Add-Member -NotePropertyName statusLine -NotePropertyValue ([pscustomobject]@{ type = 'command'; command = $cmd }) -Force
        $json | ConvertTo-Json -Depth 32 | Set-Content $settingsPath -Encoding utf8
        Write-Host "Status line set (backup: settings.json.bak-overlay)"
    } else {
        Write-Host "You already have a status line; left unchanged. Limits need: <hook> statusline"
    }
}

# 4. start with Windows, and now
if (-not $NoStartup) {
    # Same place the overlay's own "Start with Windows" setting uses.
    Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Claude overlay' -Value ('"' + $app + '"')
    Write-Host "Starts with Windows (can be turned off in the overlay settings)"
}
Start-Process $app
Write-Host "Done. Restart running Claude Code sessions (and VS Code windows) so they load the plugin."

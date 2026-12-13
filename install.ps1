# Builds Claude overlay and opens its setup window, which installs it for the
# current user (%LOCALAPPDATA%\Programs\Claude Overlay), registers the Claude
# Code plugin and sets the status line, start with Windows and shortcuts.
# The same happens when you just run a downloaded claude-overlay.exe.
#   powershell -ExecutionPolicy Bypass -File install.ps1
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
Start-Process (Join-Path $PSScriptRoot 'target\release\claude-overlay.exe') -ArgumentList '--setup'

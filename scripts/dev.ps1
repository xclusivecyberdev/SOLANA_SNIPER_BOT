# dev.ps1 — Launch bot + web UI simultaneously for local development
# Run from repo root: .\scripts\dev.ps1

param(
    [string]$Mode = "dry",
    [switch]$NoWeb
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent

Write-Host "`n=== Solana Sniper Bot — Dev Mode ($Mode) ===" -ForegroundColor Cyan

# Load .env if it exists
$envFile = Join-Path $Root ".env"
if (Test-Path $envFile) {
    Get-Content $envFile | Where-Object { $_ -match '^\s*([^#][^=]*)=(.*)$' } | ForEach-Object {
        $parts = $_ -split '=', 2
        $name  = $parts[0].Trim()
        $value = $parts[1].Trim().Trim('"')
        if ($name -and -not [System.Environment]::GetEnvironmentVariable($name)) {
            [System.Environment]::SetEnvironmentVariable($name, $value)
        }
    }
    Write-Host "  Loaded .env" -ForegroundColor Gray
}

# Start bot process
$botArgs = @()
if ($Mode -ne "dry") {
    $botArgs += "--mode", $Mode
}

$botProc = Start-Process -FilePath "cargo" `
    -ArgumentList @("run", "--release", "-p", "app") `
    -WorkingDirectory $Root `
    -PassThru `
    -NoNewWindow

Write-Host "  Bot started (PID $($botProc.Id))" -ForegroundColor Green

# Start web UI
if (-not $NoWeb) {
    $webDir = Join-Path $Root "web"
    $webProc = Start-Process -FilePath "npm" `
        -ArgumentList @("run", "dev") `
        -WorkingDirectory $webDir `
        -PassThru `
        -NoNewWindow

    Write-Host "  Web UI started (PID $($webProc.Id)) — http://localhost:5173" -ForegroundColor Green
}

Write-Host ""
Write-Host "Press Ctrl+C to stop all processes" -ForegroundColor Yellow

try {
    Wait-Process -Id $botProc.Id
} finally {
    Write-Host "`nStopping processes..." -ForegroundColor Yellow
    if (-not $botProc.HasExited) { Stop-Process -Id $botProc.Id -Force -ErrorAction SilentlyContinue }
    if (-not $NoWeb -and -not $webProc.HasExited) { Stop-Process -Id $webProc.Id -Force -ErrorAction SilentlyContinue }
    Write-Host "Done." -ForegroundColor Green
}

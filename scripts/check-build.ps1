# check-build.ps1 — Verify the workspace compiles cleanly before running
# Run from repo root: .\scripts\check-build.ps1

Set-StrictMode -Version Latest
$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

Write-Host "`n=== Build Check ===" -ForegroundColor Cyan

# cargo check is fast — just type-checks without producing binaries
Write-Host "`nRunning cargo check..." -ForegroundColor Yellow
$result = cargo check --workspace 2>&1
if ($LASTEXITCODE -eq 0) {
    Write-Host "  All crates OK" -ForegroundColor Green
} else {
    Write-Host $result -ForegroundColor Red
    Write-Host "`nBuild check FAILED" -ForegroundColor Red
    exit 1
}

# TypeScript check for the web UI
Write-Host "`nChecking web UI TypeScript..." -ForegroundColor Yellow
$webDir = Join-Path $Root "web"
if (Test-Path (Join-Path $webDir "node_modules")) {
    Set-Location $webDir
    $tsResult = npx tsc --noEmit 2>&1
    Set-Location $Root
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  TypeScript OK" -ForegroundColor Green
    } else {
        Write-Host $tsResult -ForegroundColor Red
        Write-Host "`nTypeScript check FAILED" -ForegroundColor Red
        exit 1
    }
} else {
    Write-Host "  web/node_modules not found — run setup.ps1 first" -ForegroundColor Yellow
}

Write-Host "`n=== All checks passed ===" -ForegroundColor Green

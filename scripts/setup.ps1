# setup.ps1 -- First-time setup for Windows development
# Run from the repo root: .\scripts\setup.ps1

param(
    [switch]$SkipRust,
    [switch]$SkipNode
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

Write-Host ""
Write-Host "=== Solana Sniper Bot -- Setup ===" -ForegroundColor Cyan

# --- 1. Check Rust -----------------------------------------------------------
if (-not $SkipRust) {
    Write-Host ""
    Write-Host "[1/5] Checking Rust toolchain..." -ForegroundColor Yellow

    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if ($env:PATH -notlike "*$cargoBin*") {
        $env:PATH = "$cargoBin;$env:PATH"
    }

    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Host "  Rust not found. Install from https://rustup.rs and restart your terminal." -ForegroundColor Red
        Write-Host "  Then re-run this script." -ForegroundColor Red
        exit 1
    }
    $rustVer = cargo --version
    Write-Host "  $rustVer" -ForegroundColor Green
}

# --- 2. Check Node.js --------------------------------------------------------
if (-not $SkipNode) {
    Write-Host ""
    Write-Host "[2/5] Checking Node.js..." -ForegroundColor Yellow
    if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
        Write-Host "  Node.js not found. Install from https://nodejs.org (v20+)" -ForegroundColor Red
        exit 1
    }
    $nodeVer = node --version
    Write-Host "  Node $nodeVer" -ForegroundColor Green
}

# --- 3. Create data directory ------------------------------------------------
Write-Host ""
Write-Host "[3/5] Creating data directory..." -ForegroundColor Yellow
$dataDir = Join-Path $Root "data"
if (-not (Test-Path $dataDir)) {
    New-Item -ItemType Directory -Path $dataDir | Out-Null
    Write-Host "  Created: $dataDir" -ForegroundColor Green
} else {
    Write-Host "  Already exists: $dataDir" -ForegroundColor Gray
}

# --- 4. Copy .env ------------------------------------------------------------
Write-Host ""
Write-Host "[4/5] Setting up environment file..." -ForegroundColor Yellow
$envFile    = Join-Path $Root ".env"
$envExample = Join-Path $Root ".env.example"
if (-not (Test-Path $envFile)) {
    Copy-Item $envExample $envFile
    Write-Host "  Created .env -- fill in your API keys!" -ForegroundColor Yellow
} else {
    Write-Host "  .env already exists" -ForegroundColor Gray
}

# --- 5. Install web dependencies ---------------------------------------------
Write-Host ""
Write-Host "[5/5] Installing web UI dependencies..." -ForegroundColor Yellow
$webDir = Join-Path $Root "web"
Set-Location $webDir
npm install --silent
Set-Location $Root
Write-Host "  npm packages installed" -ForegroundColor Green

# --- Done --------------------------------------------------------------------
Write-Host ""
Write-Host "=== Setup complete! ===" -ForegroundColor Cyan
Write-Host ""
Write-Host "Next steps:"
Write-Host "  1. Edit .env and fill in YELLOWSTONE_TOKEN and HELIUS_API_KEY"
Write-Host "  2. Generate or import your wallet:"
Write-Host "       cargo run --release -p app -- wallet generate"
Write-Host "       cargo run --release -p app -- wallet import --key <BASE58>"
Write-Host "  3. Build the bot:"
Write-Host "       cargo build --release"
Write-Host "  4. Launch bot + web UI together:"
Write-Host "       .\scripts\dev.ps1"
Write-Host ""

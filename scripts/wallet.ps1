# wallet.ps1 — Wallet management helper for Windows
# Usage:
#   .\scripts\wallet.ps1 generate
#   .\scripts\wallet.ps1 import-key
#   .\scripts\wallet.ps1 import-mnemonic
#   .\scripts\wallet.ps1 show-pubkey
#   .\scripts\wallet.ps1 backup

param(
    [Parameter(Position=0, Mandatory=$true)]
    [ValidateSet("generate","import-key","import-mnemonic","show-pubkey","backup")]
    [string]$Command
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent

function Invoke-Bot {
    param([string[]]$Args)
    $bin = Join-Path $Root "target\release\sniper.exe"
    if (-not (Test-Path $bin)) {
        Write-Host "Bot binary not found. Run: cargo build --release -p app" -ForegroundColor Red
        exit 1
    }
    & $bin @Args
}

switch ($Command) {
    "generate" {
        Write-Host "`nGenerating new wallet..." -ForegroundColor Cyan
        Write-Host "You will be asked to set a passphrase. Store it safely — it cannot be recovered." -ForegroundColor Yellow
        Invoke-Bot "wallet", "generate"
    }

    "import-key" {
        Write-Host "`nImport Phantom private key (base58)" -ForegroundColor Cyan
        Write-Host "Paste your private key (input is hidden):" -ForegroundColor Yellow
        $key = Read-Host -AsSecureString "Private key"
        $plain = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto(
            [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($key)
        )
        # Pass via stdin to avoid key appearing in process list
        $plain | Invoke-Bot "wallet", "import", "--key", "-"
        # Immediately zero the plain text
        $plain = $null
        [System.GC]::Collect()
        Write-Host "Key imported." -ForegroundColor Green
    }

    "import-mnemonic" {
        Write-Host "`nImport BIP39 mnemonic (12 or 24 words)" -ForegroundColor Cyan
        Write-Host "Enter your mnemonic phrase (input is hidden):" -ForegroundColor Yellow
        $mnemonic = Read-Host -AsSecureString "Mnemonic"
        $plain = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto(
            [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($mnemonic)
        )
        $plain | Invoke-Bot "wallet", "import", "--mnemonic", "-"
        $plain = $null
        [System.GC]::Collect()
        Write-Host "Mnemonic imported." -ForegroundColor Green
    }

    "show-pubkey" {
        Write-Host "`nBot wallet public key:" -ForegroundColor Cyan
        Invoke-Bot "wallet", "pubkey"
    }

    "backup" {
        $timestamp = Get-Date -Format "yyyyMMdd_HHmmss"
        $backupDir = Join-Path $Root "data\backups"
        New-Item -ItemType Directory -Path $backupDir -Force | Out-Null

        $walletSrc = Join-Path $Root "data\wallet.enc"
        $dbSrc     = Join-Path $Root "data\sniper.db"

        if (Test-Path $walletSrc) {
            $dst = Join-Path $backupDir "wallet_$timestamp.enc"
            Copy-Item $walletSrc $dst
            Write-Host "Wallet backed up: $dst" -ForegroundColor Green
        } else {
            Write-Host "No wallet.enc found — skipping" -ForegroundColor Yellow
        }

        if (Test-Path $dbSrc) {
            $dst = Join-Path $backupDir "sniper_$timestamp.db"
            Copy-Item $dbSrc $dst
            Write-Host "Database backed up: $dst" -ForegroundColor Green
        } else {
            Write-Host "No sniper.db found — skipping" -ForegroundColor Yellow
        }
    }
}

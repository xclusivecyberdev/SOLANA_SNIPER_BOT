#!/usr/bin/env bash
# backup.sh — Backup wallet.enc and sniper.db with timestamp
# Usage: bash scripts/backup.sh [destination_dir]

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TIMESTAMP="$(date +%Y%m%d_%H%M%S)"
DEST="${1:-$ROOT/data/backups}"

mkdir -p "$DEST"

WALLET="$ROOT/data/wallet.enc"
DB="$ROOT/data/sniper.db"

if [ -f "$WALLET" ]; then
    cp "$WALLET" "$DEST/wallet_${TIMESTAMP}.enc"
    chmod 400 "$DEST/wallet_${TIMESTAMP}.enc"
    echo "Wallet backed up: $DEST/wallet_${TIMESTAMP}.enc"
else
    echo "No wallet.enc found — skipping"
fi

if [ -f "$DB" ]; then
    # Use SQLite's backup API if available, otherwise plain copy
    if command -v sqlite3 &>/dev/null; then
        sqlite3 "$DB" ".backup '$DEST/sniper_${TIMESTAMP}.db'"
    else
        cp "$DB" "$DEST/sniper_${TIMESTAMP}.db"
    fi
    echo "Database backed up: $DEST/sniper_${TIMESTAMP}.db"
else
    echo "No sniper.db found — skipping"
fi

# Keep last 30 backups of each type
cd "$DEST"
ls -t wallet_*.enc  2>/dev/null | tail -n +31 | xargs -r rm --
ls -t sniper_*.db   2>/dev/null | tail -n +31 | xargs -r rm --

echo "Backup complete."

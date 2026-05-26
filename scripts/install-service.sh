#!/usr/bin/env bash
# install-service.sh — Install systemd service for VPS/Linux deployment
# Run as root: sudo bash scripts/install-service.sh

set -euo pipefail

if [ "$(id -u)" -ne 0 ]; then
    echo "Run as root: sudo bash scripts/install-service.sh" >&2
    exit 1
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY="$ROOT/target/release/sniper"
SERVICE_USER="${SUDO_USER:-sniper}"

if [ ! -f "$BINARY" ]; then
    echo "Binary not found at $BINARY. Build first: cargo build --release -p app" >&2
    exit 1
fi

echo "Installing systemd service for user: $SERVICE_USER"
echo "Binary: $BINARY"
echo "Working dir: $ROOT"

# Create the service file
cat > /etc/systemd/system/sniper-bot.service << EOF
[Unit]
Description=Solana Sniper Bot v3
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=$SERVICE_USER
WorkingDirectory=$ROOT
ExecStart=$BINARY
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal
SyslogIdentifier=sniper-bot

# Security hardening
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ReadWritePaths=$ROOT/data

# Load .env if present
EnvironmentFile=-$ROOT/.env

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable sniper-bot
echo ""
echo "Service installed."
echo ""
echo "Commands:"
echo "  systemctl start   sniper-bot   # Start the bot"
echo "  systemctl stop    sniper-bot   # Stop the bot"
echo "  systemctl status  sniper-bot   # Check status"
echo "  journalctl -u     sniper-bot -f  # Tail logs"
echo ""

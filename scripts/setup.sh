#!/usr/bin/env bash
# setup.sh -- First-time setup for Linux / VPS deployment
# Also works in Windows Git Bash for the non-build steps.
# Run from the repo root: bash scripts/setup.sh

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo ""
echo "=== Solana Sniper Bot -- Setup ==="

# --- 1. Check Rust -----------------------------------------------------------
echo ""
echo "[1/5] Checking Rust toolchain..."

# Add cargo bin to PATH in case it was just installed or not yet on PATH
export PATH="$HOME/.cargo/bin:$PATH"

if ! command -v cargo &>/dev/null; then
    echo "  Rust not found. Installing via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path

    # Source the env file if it exists (Linux), otherwise PATH above is enough
    if [ -f "$HOME/.cargo/env" ]; then
        # shellcheck source=/dev/null
        source "$HOME/.cargo/env"
    fi

    # Verify cargo is now available
    if ! command -v cargo &>/dev/null; then
        echo ""
        echo "  Rustup installed but cargo not found in PATH."
        echo "  On Windows: close this terminal, open a new one, and re-run this script."
        echo "  On Linux:   run:  source \$HOME/.cargo/env  then re-run this script."
        exit 1
    fi
fi

echo "  $(cargo --version)"

# --- 2. Check system deps (Linux only) ---------------------------------------
echo ""
echo "[2/5] Checking system dependencies..."

# Only attempt package installs on Linux
if [[ "$(uname -s)" == "Linux" ]]; then
    if command -v apt-get &>/dev/null; then
        sudo apt-get install -y --no-install-recommends \
            pkg-config libssl-dev protobuf-compiler build-essential curl 2>/dev/null || true
    elif command -v yum &>/dev/null; then
        sudo yum install -y openssl-devel protobuf-compiler gcc 2>/dev/null || true
    fi
    echo "  System deps OK"
else
    echo "  Skipping system package install (not Linux)"
    echo "  If building fails, ensure protobuf-compiler is installed."
fi

# --- 3. Create data directory ------------------------------------------------
echo ""
echo "[3/5] Creating data directory..."
mkdir -p data
if [[ "$(uname -s)" == "Linux" ]]; then
    chmod 700 data
fi
echo "  data/ created"

# --- 4. Copy .env ------------------------------------------------------------
echo ""
echo "[4/5] Setting up environment file..."
if [ ! -f ".env" ]; then
    cp .env.example .env
    echo "  Created .env -- edit it and fill in your API keys!"
else
    echo "  .env already exists"
fi

# --- 5. Build release binary (Linux only) ------------------------------------
echo ""
if [[ "$(uname -s)" == "Linux" ]]; then
    echo "[5/5] Building release binary..."
    cargo build --release -p app
    echo "  Built: target/release/sniper"
else
    echo "[5/5] Skipping build on Windows Git Bash -- use PowerShell:"
    echo "       cargo build --release -p app"
fi

echo ""
echo "=== Setup complete! ==="
echo ""
echo "Next steps:"
echo "  1. Edit .env and fill in YELLOWSTONE_TOKEN / HELIUS_API_KEY"
echo "  2. Generate or import your wallet:"
echo "       ./target/release/sniper wallet generate        # Linux"
echo "       cargo run --release -p app -- wallet generate  # Windows"
echo "  3. Run in dry mode (default):"
echo "       ./target/release/sniper        # Linux"
echo "       .\\scripts\\dev.ps1             # Windows"
if [[ "$(uname -s)" == "Linux" ]]; then
    echo "  4. Install systemd service (production):"
    echo "       sudo bash scripts/install-service.sh"
fi
echo ""

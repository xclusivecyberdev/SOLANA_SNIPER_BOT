# Solana Sniper Bot — Single-Operator Edition v3

A personal-use, single-wallet Solana memecoin sniper with a full rug pre-detection engine, tiered exit management, a React web dashboard, and Telegram mobile control. Built entirely in Rust with a 14-crate async workspace.

---

## Table of Contents

1. [Features](#features)
2. [Architecture](#architecture)
3. [Prerequisites](#prerequisites)
4. [Installation](#installation)
5. [Wallet Setup](#wallet-setup)
6. [Configuration](#configuration)
7. [Running the Bot](#running-the-bot)
8. [Web Dashboard](#web-dashboard)
9. [Telegram Bot](#telegram-bot)
10. [Strategies](#strategies)
11. [Safety Checks](#safety-checks)
12. [Threat Engine](#threat-engine)
13. [Exit Logic](#exit-logic)
14. [Scripts Reference](#scripts-reference)
15. [Docker / VPS Deployment](#docker--vps-deployment)
16. [Security Notes](#security-notes)
17. [Troubleshooting](#troubleshooting)

---

## Features

### Detection
- **Pump.fun launches** — detected at `CommitmentLevel::Processed` via Yellowstone gRPC (Helius LaserStream)
- **Pump.fun → PumpSwap / Raydium migrations** — triggered on LP creation event
- **Late bonding-curve entries** — 85–95% curve fill, controlled slippage
- **LetsBonk launches** — monitored separately
- **Raydium new pools** — AMM v4 pool creation
- **Wallet copy-trading** — watched wallets list with per-wallet enable/disable
- **Conviction bypass** — separate wallet list that skips discretionary safety filters

### Rug Pre-Detection
Six on-chain behavioral signals produce a continuous **ThreatScore (0–100)**:
1. Dev wallet activity (sell, transfer)
2. Top-holder concentration change
3. LP removal / liquidity drain
4. Suspicious transaction patterns (coordinated wallets)
5. Bonding curve manipulation
6. Activity freeze (no swaps for age-calibrated window)

### Execution
- Jito MEV bundle + RPC dual-path (first confirmation wins)
- Adaptive priority fees (90th-percentile recent slots)
- Pool-aware position sizing (constant-product AMM impact formula)
- Pre-warmed transaction templates
- Multi-provider RPC pool with circuit breakers (Helius, Shyft, Triton)

### Exit Management
- Laddered take-profits: 25% at 2×, 25% at 3×, 25% at 5×, 25% moonbag held
- Profit-lock floors: peak +60% → floor at +40%; peak +100% → floor +75%; peak +150% → floor +120%; peak +220% → floor +180%
- Safety floor: once peak ≥ +25%, never exit below +20%
- Hard stop loss (default −40%)
- Time-based exit: age > 90 min AND PnL between −10% and +20%
- Threat-driven exits: dev sell, LP removal, ThreatScore ≥ 90 (all non-configurable)

### Interfaces
- **React web dashboard** — positions, threats, live log, trades, cost ledger, settings
- **Telegram bot** — full command set + inline sell/buy buttons on every trade card
- **HTTP API** — `axum` REST + WebSocket on port 3030

---

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      app/src/main.rs                        │
│  Config → Wallet unlock → Storage → Price feed → RPC pool  │
│  → Yellowstone stream → Strategy fanout → HTTP server       │
│  → Telegram bot → Heartbeat writer → ATA sweeper           │
└──────────────────────────┬──────────────────────────────────┘
                           │ ChainEvent broadcast
           ┌───────────────┼───────────────┐
           ▼               ▼               ▼
    pump_launch      pump_migration   letsbonk_launch  …(7 strategies)
           │
           ▼ BuyIntent
    ┌──────────────┐    ┌──────────────┐
    │ SafetyChecker│    │  Executor    │ ← Jito bundle + RPC dual-path
    └──────────────┘    └──────┬───────┘
                               │ Position opened
                    ┌──────────┴──────────┐
                    ▼                     ▼
            ThreatEngine           PositionManager
          (6 signals, 5s)       (TP tiers, floors, stops)
                    │
                    └──► ThreatEvent broadcast ──► WebSocket /ws/threats
```

### Crate Layout

| Crate | Responsibility |
|---|---|
| `core-types` | Shared enums/structs: `ChainEvent`, `Position`, `ThreatScore`, `BuyIntent` |
| `core-config` | TOML schema + hot-reload diff (no restart needed for `[HOT-RELOAD]` sections) |
| `core-telemetry` | Structured log broadcast; WebSocket log stream |
| `core-crypto` | Argon2id + AES-256-GCM wallet encryption; BIP39 mnemonic; SLIP-0010 derivation |
| `core-storage` | SQLite (WAL mode) via sqlx; `DashSet` rugger cache |
| `core-pricing` | SOL/USD cascade: Jupiter → CoinGecko → Binance → Kraken |
| `chain-solana` | Yellowstone gRPC subscriptions; transaction parsers; all program IDs |
| `safety` | 13 safety checks with bypassable / non-bypassable split |
| `threat-engine` | 6-signal scorer; `ThreatEvent` broadcast; activity-freeze detection |
| `strategies` | 7 strategy implementations; conviction bypass logic |
| `execution` | `Executor::buy/sell`; Jito tip calculation; pool-aware sizing; shadow mode |
| `position-manager` | Exit logic; profit-lock floors; safety floor; TP ladder |
| `interfaces` | `axum` HTTP+WS server; `teloxide` Telegram bot with chat-id auth |
| `ops` | Watchdog; heartbeat writer; dead-ATA sweeper; shadow mode constant |

---

## Prerequisites

| Dependency | Version | Notes |
|---|---|---|
| Rust | stable ≥ 1.81 | Install via [rustup.rs](https://rustup.rs) |
| Node.js | ≥ 20 | For the web UI |
| protobuf-compiler | any | Required for Yellowstone gRPC |
| Helius API key | — | Provides both LaserStream gRPC and HTTP RPC |

---

## Installation

### Windows (development)

```powershell
# Clone the repo
git clone <your-repo-url> Solana_Sniper_Bot
cd Solana_Sniper_Bot

# Run the setup script
.\scripts\setup.ps1
```

The script checks Rust and Node, creates the `data/` directory, copies `.env.example` to `.env`, and installs npm packages for the web UI.

### Linux / VPS

```bash
git clone <your-repo-url> sniper
cd sniper
bash scripts/setup.sh
```

This installs system dependencies, builds the release binary, and creates `data/`.

### Manual build

```bash
# Rust backend
cargo build --release -p app

# Web UI
cd web && npm install && npm run build
```

---

## Wallet Setup

The bot wallet private key is **never stored in plaintext**. It is encrypted at rest using Argon2id (64 MB memory, 3 iterations, parallelism 4) + AES-256-GCM and zeroized from memory on exit.

### Generate a new wallet

```bash
# Linux / release binary
./target/release/sniper wallet generate

# Windows (cargo)
cargo run --release -p app -- wallet generate
```

You will be prompted to set a passphrase. **Store this passphrase securely** — it cannot be recovered.

### Import a Phantom wallet

```bash
# Base58 private key (Phantom exports this)
./target/release/sniper wallet import --key <BASE58_PRIVATE_KEY>

# Windows helper (hides key from terminal history)
.\scripts\wallet.ps1 import-key
```

### Import from BIP39 mnemonic

```bash
./target/release/sniper wallet import --mnemonic
# Prompts for your 12 or 24-word phrase

# Windows helper
.\scripts\wallet.ps1 import-mnemonic
```

The bot uses SLIP-0010 Ed25519 derivation path `m/44'/501'/0'/0'` — the same path as Phantom — so the same mnemonic always produces the same keypair.

### Show the bot's public key

```bash
./target/release/sniper wallet pubkey
# or
.\scripts\wallet.ps1 show-pubkey
```

### Headless / VPS passphrase

For automated restarts without interactive input, store the passphrase in a file with restricted permissions:

```bash
echo -n "your_passphrase" > /etc/sniper/passphrase
chmod 400 /etc/sniper/passphrase
chown root:root /etc/sniper/passphrase
```

Then set in `config.toml`:
```toml
[wallet]
passphrase_file = "/etc/sniper/passphrase"
```

---

## Configuration

All configuration lives in `config.toml`. Sections marked `[HOT-RELOAD]` can be updated at runtime via `POST /api/hot-reload` (or through the Settings page in the web UI) **without restarting the bot**.

### Key sections

```toml
[bot]
mode = "dry"           # "dry" | "shadow" | "live"  — start here, progress carefully
log_level = "info"     # trace | debug | info | warn | error

[rpc]
yellowstone_endpoint = "https://mainnet.helius-rpc.com:443"
yellowstone_token = ""  # or set YELLOWSTONE_TOKEN env var

[[rpc.providers]]
name = "helius"
http_url = "https://mainnet.helius-rpc.com"
token = ""             # or HELIUS_API_KEY env var
weight = 3

[jito]
enabled = true
base_tip_lamports = 100_000   # ~0.0001 SOL
max_tip_lamports  = 5_000_000 # ~0.005 SOL

[strategies.pump_launch]
enabled = false          # enable only after shadow testing passes
position_size_usd = "25.00"
max_concurrent_positions = 3
daily_sol_loss_limit = "1.0"
pre_buy_stall_sell = true    # sell laggards before new buys

[exit]
hard_stop_loss_pct = "-40"
safety_floor_activation_pct = "25"
safety_floor_level_pct = "20"
time_based_exit_minutes = 90

[session]
daily_loss_limit_sol = "2.0"
peak_drawdown_guard_pct = "30"
```

Environment variables override config.toml values. See `.env.example` for the full list.

---

## Running the Bot

### Mode progression — follow this order

```
dry  →  shadow  →  live
```

**Dry mode** (default): All logic runs but no transactions are submitted. Safe for initial testing.

**Shadow mode**: Real transactions submitted at exactly 0.0001 SOL (100,000 lamports). Validates the full pipeline — safety checks, tx building, submission, confirmation — without risking meaningful capital. Run for at least 24–48 hours before going live.

**Live mode**: Real capital. Requires a typed confirmation to enable.

### Starting the bot

```bash
# Windows — dev mode (bot + web UI together)
.\scripts\dev.ps1

# Linux — release binary
./target/release/sniper

# With environment variables
YELLOWSTONE_TOKEN=xxx HELIUS_API_KEY=xxx ./target/release/sniper
```

### Switching modes (requires typed confirmation)

Via web UI: Settings → top bar Mode button → type `SHADOW` or `LIVE`.

Via API:
```bash
curl -X POST http://localhost:3030/api/mode \
  -H "Content-Type: application/json" \
  -d '{"mode":"shadow","confirm":"SHADOW"}'
```

---

## Web Dashboard

Start the dev server (proxies API calls to the bot):

```bash
cd web
npm run dev
# Open http://localhost:5173
```

For production (serves pre-built static files via nginx):

```bash
cd web && npm run build
# Then serve dist/ with any static server, proxying /api and /ws to port 3030
```

### Pages

| Page | URL | Description |
|---|---|---|
| Dashboard | `/` | Live positions, stat cards, threat feed, recent trades |
| Log | `/log` | Streaming bot log with level/text filter and auto-scroll |
| Threats | `/threats` | Live threat events + known rugger registry |
| Trades | `/trades` | Full trade history and cost ledger breakdown |
| Watchlist | `/watchlist` | Add/remove copy-trade and conviction wallets |
| Review | `/review` | Manual review queue — approve with custom size or reject |
| Settings | `/settings` | Wallet, strategies, exit config, threat weights, safety thresholds |

All settings changes POST to `/api/hot-reload` — no restart needed for hot-reloadable sections.

---

## Telegram Bot

Set `telegram.enabled = true` in `config.toml` and provide a `bot_token` + `chat_id`. Every incoming update that doesn't match your `chat_id` is silently dropped.

### Commands

| Command | Action |
|---|---|
| `/status` | Mode, kill switch state, open positions, SOL/USD price |
| `/positions` | List all open positions with threat scores |
| `/threats` | Recent threat events |
| `/pause` | Stop new buys (existing positions continue) |
| `/resume` | Resume normal operation |
| `/halt` | Emergency: activate kill switch, exit all positions |
| `/buy <mint> <usd>` | Manual buy (all non-bypassable safety checks still apply) |
| `/setbuy <usd>` | Change default position size for all strategies |
| `/summary` | Session PnL card |
| `/total` | 24h PnL with full cost ledger breakdown |
| `/sweep` | Trigger dead-ATA rent reclaim now |

### Inline buttons

Every trade notification card includes:
- **Sell 25% / 50% / 75% / 100%** — sell a fraction immediately
- **Refresh** — pull fresh threat score

Migration candidate alerts include **Force Buy $10 / $25 / $50 / Custom** buttons.

---

## Strategies

All strategies are independently enabled/disabled in `config.toml` and can be hot-reloaded.

| Strategy | Trigger | Default size | Notes |
|---|---|---|---|
| `pump_launch` | New Pump.fun token create | $25 | Fastest path; stall-sell enabled |
| `pump_migration` | Pump.fun → PumpSwap/Raydium LP creation | $25 | LP burn check non-bypassable |
| `pump_late_curve` | Bonding curve 85–95% filled | $15 | Tighter position limits |
| `letsbonk_launch` | LetsBonk new token | $20 | |
| `raydium_new_pool` | Raydium AMM v4 pool creation | $20 | |
| `wallet_copy` | Watched wallet executes a buy | $20 | Mirrors entries, not exits |
| `conviction` | Conviction wallet buys | $50 | Bypasses discretionary checks only |

**Pre-buy stall sell** (`pre_buy_stall_sell = true`): Before opening a new position, any open position that is losing AND has had no price movement above its entry for > 10 minutes is sold first. Prevents capital being tied up in dead tokens.

---

## Safety Checks

13 checks run before every buy. Split into two categories:

### Non-bypassable (checks 1, 2, 3, 5, 13)

These **cannot** be overridden by force-buy, conviction mode, or any other mechanism:

| # | Check | Fail condition |
|---|---|---|
| 1 | Mint authority | Not revoked |
| 2 | Freeze authority | Not revoked |
| 3 | LP burn / lock | LP tokens not burned or locked (migrations only) |
| 5 | Known rugger | Deployer address is in the known-rugger registry |
| 13 | Slippage cap | Estimated price impact > `max_price_impact_pct` (default 3%) |

### Bypassable by conviction strategy

| # | Check | Default threshold |
|---|---|---|
| 4 | Top-10 holder concentration | Age-aware: 55% / 50% / 40% / 30% |
| 6 | GoPlus security scan | Timeout: 50 ms; skip if inconclusive |
| 7 | Min liquidity SOL | 5 SOL |
| 8 | Bonding curve % | ≤ 80% filled |
| 9 | Deployer single-wallet supply | ≤ 15% |
| 10 | Min deployer SOL balance | ≥ 0.05 SOL |
| 11 | Metadata validity | Routes to review queue (not auto-reject) |
| 12 | Tx velocity | ≤ 200 unique buyers in last 120 s |

---

## Threat Engine

Runs as a background task per open position, evaluating all 6 signals on every relevant chain event plus a 5-second activity-freeze check.

### Signal weights (configurable, hot-reloadable)

| Signal | Default weight | Trigger |
|---|---|---|
| Dev wallet | 35 | Dev sells or transfers significant supply |
| Top holder | 25 | Top-10 concentration increases sharply |
| Liquidity pool | 20 | LP balance decreases |
| Tx pattern | 15 | Coordinated multi-wallet selling |
| Bonding curve | 10 | Curve manipulation detected |
| Activity freeze | 12 | No swaps for age-calibrated window |

### Action thresholds

| Score | Action |
|---|---|
| 31–59 | Reduce position by 25% |
| 60–79 | Reduce position by 50% |
| 80–89 | Reduce position by 75% |
| ≥ 90 | **Immediate full exit** (non-configurable) |

### Activity freeze thresholds (age-aware)

| Position age | Freeze threshold |
|---|---|
| < 2 minutes | 20 seconds of no activity |
| 2–5 minutes | 12 seconds |
| > 5 minutes | 6 seconds |

Frozen AND losing (≤ −10%): +25 to score. Extended freeze (1.5× threshold) AND < +25% gain: +20 additional.

### Automatic rugger recording

When a position exits via `ThreatEngine`, `DevSell`, or `LpRemoval`, the deployer address is automatically added to the known-rugger registry and the in-memory `DashSet` cache (O(1) lookup in the buy hot path).

---

## Exit Logic

Exit checks run in priority order — the highest-priority trigger wins.

```
1. ThreatScore ≥ 90            → immediate full exit (non-configurable)
2. Dev sell / LP removal        → immediate full exit (non-configurable)
3. Profit-lock floor breach     → sell to recover floor level
4. Safety floor breach          → never sell below +20% once peak ≥ +25%
5. Laddered TP hit              → partial sell per tier
6. Hard stop loss               → full exit (default −40%)
7. Time-based exit              → full exit if age > 90 min AND PnL −10% to +20%
```

### Laddered take-profits

```
2×  → sell 25%  (first tier)
3×  → sell 25%  (second tier)
5×  → sell 25%  (third tier)
      keep 25%  (moonbag — held indefinitely)
```

### Profit-lock floors

Once a peak is seen, the floor activates and becomes a hard minimum. If price falls below the floor, the position exits immediately.

```
Peak +60%  → floor at +40%
Peak +100% → floor at +75%
Peak +150% → floor at +120%
Peak +220% → floor at +180%
```

All exit transactions are submitted via **Jito bundle** to prevent sandwich MEV.

---

## Scripts Reference

All scripts live in the `scripts/` directory.

| Script | Platform | Purpose |
|---|---|---|
| `setup.ps1` | Windows | First-time setup: check deps, create `data/`, copy `.env`, install npm |
| `setup.sh` | Linux | First-time setup + build release binary |
| `dev.ps1` | Windows | Launch bot + web UI dev server simultaneously |
| `wallet.ps1` | Windows | `generate`, `import-key`, `import-mnemonic`, `show-pubkey`, `backup` |
| `backup.sh` | Linux | Timestamped backup of `wallet.enc` + `sniper.db` (keeps last 30) |
| `install-service.sh` | Linux | Install hardened systemd unit for production |
| `check-build.ps1` | Windows | `cargo check --workspace` + TypeScript check before running |

```powershell
# Quick start on Windows
.\scripts\setup.ps1
.\scripts\wallet.ps1 generate
.\scripts\dev.ps1
```

```bash
# Quick start on Linux
bash scripts/setup.sh
./target/release/sniper wallet generate
./target/release/sniper
```

---

## Docker / VPS Deployment

### Docker Compose (local)

```bash
cp .env.example .env
# Fill in YELLOWSTONE_TOKEN, HELIUS_API_KEY, TELEGRAM_BOT_TOKEN, TELEGRAM_CHAT_ID

docker compose up -d
# Bot API: http://localhost:3030
# Web UI:  http://localhost:5173
```

The bot container mounts `./data/` for the wallet file and database.

### VPS (systemd)

```bash
# On the server
git clone <your-repo-url> /opt/sniper
cd /opt/sniper
bash scripts/setup.sh

# Generate or copy your wallet.enc
./target/release/sniper wallet generate

# Install and start the service
sudo bash scripts/install-service.sh
sudo systemctl start sniper-bot

# Tail logs
journalctl -u sniper-bot -f
```

---

## Security Notes

- **Private key never in plaintext**: encrypted with Argon2id (64 MB / 3 iterations / parallelism 4) + AES-256-GCM before writing to disk. Zeroized from memory on exit using the `Zeroizing` wrapper.
- **Telegram auth**: every incoming update checks `msg.chat.id == configured_chat_id`. Mismatches are silently dropped — no response, no error.
- **Non-bypassable safety checks**: checks 1, 2, 3, 5, and 13 cannot be overridden at any call site, including force-buy, conviction, and Telegram `/buy` commands. They are enforced at the `Executor::buy()` layer, not the strategy layer.
- **No secrets in logs**: API keys and the passphrase are never written to the log output.
- **Kill switch**: activating the kill switch stops all new buys instantly. Existing positions continue to be managed. Requires typed `HALT` confirmation in the web UI.
- **Daily loss limit**: halts all trading when reached. Does not auto-reset — requires manual action to resume.
- **Mode confirmation**: switching from dry→shadow requires typing `SHADOW`; from shadow→live requires typing `LIVE`. The bot refuses to accept `LIVE` mode if it has never been run in shadow mode.

---

## Troubleshooting

### Bot fails to connect to Yellowstone gRPC

```
ERROR chain_solana::yellowstone: gRPC connection failed
```

- Verify `YELLOWSTONE_TOKEN` is set and valid for your Helius plan.
- Check that `yellowstone_endpoint` uses port 443 (`https://mainnet.helius-rpc.com:443`).
- Helius LaserStream requires a paid plan — confirm your subscription is active.

### Wallet unlock fails on startup

```
ERROR app: Failed to decrypt wallet
```

- Ensure `data/wallet.enc` exists. Run `wallet generate` or `wallet import` first.
- The passphrase entered must exactly match the one used during wallet creation/import.
- If using `passphrase_file`, verify the file exists, has mode 400, and contains no trailing newline (use `printf` not `echo`).

### Safety check failing on every token

Check `config.toml` thresholds. The most common causes:
- `min_liquidity_sol` too high for low-cap tokens — try lowering to `"2"`.
- `go_plus_enabled = true` with `go_plus_timeout_ms = 50` — increase to `200` if GoPlus is slow.
- `max_bonding_curve_pct = "80"` — late-curve entries may have higher fill rates.

### Web UI shows "Connecting…"

- Verify the bot is running on port 3030.
- In dev mode, the Vite dev server proxies `/api` and `/ws` — confirm `vite.config.ts` proxy target matches your bot's address.
- Check browser console for WebSocket connection errors.

### TypeScript build errors in web UI

```bash
cd web
npm install          # ensure deps are installed
npx tsc --noEmit     # see full error list
```

Or run `.\scripts\check-build.ps1` on Windows for a combined Rust + TypeScript check.

### High priority fees

The bot targets the 90th-percentile fee from recent slots. During network congestion this can spike. Adjust in `config.toml`:
```toml
[priority_fee]
percentile_target = 75      # lower percentile = lower fees, slower landing
emergency_multiplier = 5.0  # multiplier for threat-engine exits
```

### Cargo build fails: `protobuf-compiler not found`

```bash
# Ubuntu / Debian
sudo apt-get install protobuf-compiler

# macOS
brew install protobuf

# Windows — download from https://github.com/protocolbuffers/protobuf/releases
# and add to PATH
```

---

## Cost Ledger

Every fee, tip, and rent reclaim is recorded in SQLite and visible on the Trades page. Categories:

| Category | Description |
|---|---|
| `PriorityFee` | Compute unit price paid per transaction |
| `JitoTip` | MEV tip paid to Jito for bundle inclusion |
| `NetworkFee` | Base Solana transaction fee (5000 lamports) |
| `RentReclaimed` | SOL recovered by closing dead ATAs (shown as positive) |

The lifetime net friction number (`total fees + tips − rent reclaimed`) is shown on the dashboard.

---

## License

MIT — for personal use only. No warranty. Do your own research before trading.

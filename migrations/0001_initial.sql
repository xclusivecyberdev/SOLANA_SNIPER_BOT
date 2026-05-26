-- Bot state
CREATE TABLE IF NOT EXISTS bot_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

-- Kill switch state
INSERT OR IGNORE INTO bot_state (key, value) VALUES ('kill_switch', 'false');
INSERT OR IGNORE INTO bot_state (key, value) VALUES ('mode', 'dry');

-- Open and closed positions
CREATE TABLE IF NOT EXISTS positions (
    id TEXT PRIMARY KEY,
    mint TEXT NOT NULL,
    pool TEXT NOT NULL,
    program TEXT NOT NULL,
    strategy TEXT NOT NULL,
    status TEXT NOT NULL,
    sol_invested INTEGER NOT NULL,
    usd_invested TEXT NOT NULL,
    token_amount INTEGER NOT NULL,
    token_amount_remaining INTEGER NOT NULL,
    entry_snapshot TEXT NOT NULL,  -- JSON
    tp_tiers TEXT NOT NULL,        -- JSON
    peak_multiplier TEXT NOT NULL DEFAULT '1',
    profit_lock_floor TEXT,
    safety_floor_active INTEGER NOT NULL DEFAULT 0,
    threat_score INTEGER NOT NULL DEFAULT 0,
    buy_signature TEXT NOT NULL,
    sell_signatures TEXT NOT NULL DEFAULT '[]',
    token_name TEXT,
    token_symbol TEXT,
    opened_at INTEGER NOT NULL,
    closed_at INTEGER,
    realized_pnl_sol TEXT,
    realized_pnl_usd TEXT,
    exit_reason TEXT,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
    updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_positions_status ON positions(status);
CREATE INDEX IF NOT EXISTS idx_positions_mint ON positions(mint);
CREATE INDEX IF NOT EXISTS idx_positions_opened_at ON positions(opened_at);

-- Individual trade records (buys and sells)
CREATE TABLE IF NOT EXISTS trades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    position_id TEXT NOT NULL REFERENCES positions(id),
    mint TEXT NOT NULL,
    pool TEXT NOT NULL,
    strategy TEXT NOT NULL,
    side TEXT NOT NULL,  -- 'buy' or 'sell'
    sol_amount INTEGER NOT NULL,
    token_amount INTEGER NOT NULL,
    price_sol TEXT NOT NULL,
    price_usd TEXT NOT NULL,
    signature TEXT NOT NULL,
    slot INTEGER NOT NULL,
    timestamp INTEGER NOT NULL,
    priority_fee_lamports INTEGER NOT NULL DEFAULT 0,
    jito_tip_lamports INTEGER NOT NULL DEFAULT 0,
    realized_slippage_bps INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_trades_position ON trades(position_id);
CREATE INDEX IF NOT EXISTS idx_trades_mint ON trades(mint);
CREATE INDEX IF NOT EXISTS idx_trades_timestamp ON trades(timestamp);

-- Cost ledger: lifetime friction tracking
CREATE TABLE IF NOT EXISTS cost_ledger (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trade_id INTEGER REFERENCES trades(id),
    category TEXT NOT NULL,  -- 'priority_fee','jito_tip','rent','failed_tx','slippage_realized','rent_reclaimed','withdrawal'
    amount_lamports INTEGER NOT NULL,
    amount_usd TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_cost_ledger_category ON cost_ledger(category);
CREATE INDEX IF NOT EXISTS idx_cost_ledger_timestamp ON cost_ledger(timestamp);

-- Known rug deployers
CREATE TABLE IF NOT EXISTS known_ruggers (
    deployer_address TEXT PRIMARY KEY,
    rug_confirmed_at INTEGER NOT NULL,
    token_mint TEXT NOT NULL,
    token_name TEXT,
    loss_estimate_sol REAL,
    evidence TEXT NOT NULL DEFAULT '{}',  -- JSON
    notes TEXT,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

-- Watched wallets for copy-trading and conviction
CREATE TABLE IF NOT EXISTS watched_wallets (
    address TEXT PRIMARY KEY,
    label TEXT,
    is_conviction INTEGER NOT NULL DEFAULT 0,
    copy_sells INTEGER NOT NULL DEFAULT 1,
    position_size_usd TEXT,
    max_stale_ms INTEGER NOT NULL DEFAULT 30000,
    hit_count INTEGER NOT NULL DEFAULT 0,
    win_count INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
    updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

-- Threat events log (for replay and analysis)
CREATE TABLE IF NOT EXISTS threat_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    position_id TEXT NOT NULL,
    mint TEXT NOT NULL,
    total_score INTEGER NOT NULL,
    signal_kind TEXT NOT NULL,
    signal_description TEXT NOT NULL,
    weight_contribution INTEGER NOT NULL,
    recommended_action TEXT NOT NULL,
    price_at_trigger TEXT,
    timestamp INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_threat_events_position ON threat_events(position_id);
CREATE INDEX IF NOT EXISTS idx_threat_events_timestamp ON threat_events(timestamp);

-- Per-trade latency log
CREATE TABLE IF NOT EXISTS latency_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trade_id INTEGER REFERENCES trades(id),
    position_id TEXT,
    stage TEXT NOT NULL,   -- 'event_arrival','parse_complete','safety_complete','sizing_complete','tx_built','tx_signed','tx_submitted','first_confirm'
    duration_us INTEGER NOT NULL,  -- microseconds
    budget_us INTEGER,
    over_budget INTEGER NOT NULL DEFAULT 0,
    timestamp INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

-- Manual review queue (safety check 11 failures)
CREATE TABLE IF NOT EXISTS review_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mint TEXT NOT NULL,
    pool TEXT,
    strategy TEXT NOT NULL,
    failure_reason TEXT NOT NULL,
    event_data TEXT NOT NULL,  -- JSON
    status TEXT NOT NULL DEFAULT 'pending',  -- 'pending','approved','rejected'
    reviewed_at INTEGER,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

-- Replay corpus index
CREATE TABLE IF NOT EXISTS replay_corpus (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mint TEXT NOT NULL,
    category TEXT NOT NULL,  -- 'rug' or 'winner'
    confirmed_outcome TEXT,
    tx_sequence TEXT NOT NULL,  -- JSON array of signatures
    notes TEXT,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

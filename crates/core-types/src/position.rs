use serde::{Deserialize, Serialize};
use rust_decimal::Decimal;
use chrono::{DateTime, Utc};
use solana_sdk::pubkey::Pubkey;
use uuid::Uuid;
use super::events::Program;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PositionStatus {
    Open,
    Selling,
    Closed,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrategySource {
    PumpLaunch,
    PumpMigration,
    PumpLateCurve,
    LetsBonkLaunch,
    RaydiumNewPool,
    WalletCopy,
    Conviction,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExitReason {
    TakeProfit,
    StopLoss,
    TimeBased,
    ThreatEngine,
    DevSell,
    LpRemoval,
    CoordinatedDump,
    ActivityFreeze,
    MintAuthorityChanged,
    Manual,
    StallSell,
}

/// Snapshot of pool/position state at entry time
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntrySnapshot {
    pub entry_price_sol: Decimal,
    pub entry_price_usd: Decimal,
    pub lp_sol_at_entry: u64,
    pub lp_token_at_entry: u64,
    pub bonding_curve_pct_at_entry: Option<Decimal>,
    pub holder_list: Vec<Pubkey>,
    pub deployer: Pubkey,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
}

/// A laddered take-profit tier
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TpTier {
    pub trigger_multiplier: Decimal,
    pub sell_pct: Decimal,
    pub executed: bool,
}

/// An open or closed trading position
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub id: Uuid,
    pub mint: Pubkey,
    pub pool: Pubkey,
    pub program: Program,
    pub strategy: StrategySource,
    pub status: PositionStatus,

    /// Lamports of SOL spent on buy
    pub sol_invested: u64,
    /// USD value of investment at entry time
    pub usd_invested: Decimal,
    /// Token amount held (in native token decimals)
    pub token_amount: u64,
    /// Current token amount remaining (after partial sells)
    pub token_amount_remaining: u64,

    pub entry_snapshot: EntrySnapshot,
    pub tp_tiers: Vec<TpTier>,

    /// Peak gain seen since entry (as a multiplier, e.g. 2.5 = +150%)
    pub peak_multiplier: Decimal,
    /// Current profit-lock floor level activated (multiplier)
    pub profit_lock_floor: Option<Decimal>,
    /// Safety floor activated (never sell below +20% once +25% reached)
    pub safety_floor_active: bool,

    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,

    /// Realized PnL in SOL (set on close)
    pub realized_pnl_sol: Option<Decimal>,
    /// Realized PnL in USD (set on close)
    pub realized_pnl_usd: Option<Decimal>,
    pub exit_reason: Option<ExitReason>,

    /// Current threat score (0-100)
    pub threat_score: u8,

    /// Tx signatures for audit trail
    pub buy_signature: String,
    pub sell_signatures: Vec<String>,

    /// Name/symbol if available
    pub token_name: Option<String>,
    pub token_symbol: Option<String>,
}

impl Position {
    pub fn current_multiplier(&self, current_price_sol: Decimal) -> Decimal {
        if self.entry_snapshot.entry_price_sol.is_zero() {
            return Decimal::ONE;
        }
        current_price_sol / self.entry_snapshot.entry_price_sol
    }

    pub fn is_profitable(&self, current_price_sol: Decimal) -> bool {
        self.current_multiplier(current_price_sol) > Decimal::ONE
    }

    pub fn pnl_pct(&self, current_price_sol: Decimal) -> Decimal {
        (self.current_multiplier(current_price_sol) - Decimal::ONE) * Decimal::from(100)
    }
}

/// Intent to buy, passed through safety checks before execution
#[derive(Debug, Clone)]
pub struct BuyIntent {
    pub mint: Pubkey,
    pub pool: Pubkey,
    pub program: Program,
    pub strategy: StrategySource,
    pub target_usd: Decimal,
    pub trigger_event_slot: u64,
    pub trigger_event_signature: String,
    /// Whether this bypasses discretionary safety checks (conviction strategy)
    pub bypass_discretionary: bool,
    pub token_name: Option<String>,
    pub token_symbol: Option<String>,
}

/// A completed trade record (written to DB)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub id: i64,
    pub position_id: String,
    pub mint: String,
    pub pool: String,
    pub strategy: StrategySource,
    pub side: TradeSide,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub price_sol: Decimal,
    pub price_usd: Decimal,
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub priority_fee_lamports: u64,
    pub jito_tip_lamports: u64,
    pub realized_slippage_bps: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeSide {
    Buy,
    Sell,
}

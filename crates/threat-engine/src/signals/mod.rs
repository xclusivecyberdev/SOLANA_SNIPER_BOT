pub mod dev_wallet;
pub mod holder_behavior;
pub mod liquidity_watch;
pub mod tx_pattern;
pub mod bonding_curve;
pub mod activity_freeze;
pub mod social_decay;

use core_types::{ThreatSignal, ThreatSignalKind, SwapEvent, LiquidityChangeEvent, WalletSwapEvent};
use chrono::Utc;
use rust_decimal::Decimal;

/// Context passed to each signal evaluator
pub struct SignalContext<'a> {
    pub position_id: uuid::Uuid,
    pub mint: solana_sdk::pubkey::Pubkey,
    pub entry_sol_price: Decimal,
    pub entry_lp_sol: u64,
    pub entry_time: chrono::DateTime<Utc>,
    pub deployer: solana_sdk::pubkey::Pubkey,
    pub top_holders: &'a [solana_sdk::pubkey::Pubkey],
    pub weights: &'a core_types::config_types::SignalWeights,
}

impl<'a> SignalContext<'a> {
    pub fn position_age_secs(&self) -> i64 {
        (Utc::now() - self.entry_time).num_seconds()
    }
}

pub fn make_signal(
    kind: ThreatSignalKind,
    description: impl Into<String>,
    contribution: u8,
    raw_value: f64,
) -> ThreatSignal {
    ThreatSignal {
        kind,
        description: description.into(),
        weight_contribution: contribution,
        raw_value,
        triggered_at: Utc::now(),
    }
}

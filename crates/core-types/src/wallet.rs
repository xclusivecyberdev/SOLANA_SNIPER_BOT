use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use solana_sdk::pubkey::Pubkey;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchedWallet {
    pub address: Pubkey,
    pub label: Option<String>,
    pub is_conviction: bool,
    pub copy_sells: bool,
    pub position_size_usd: Option<rust_decimal::Decimal>,
    pub max_stale_ms: u64,
    pub added_at: DateTime<Utc>,
    pub hit_count: u32,
    pub win_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnownRugger {
    pub deployer_address: String,
    pub rug_confirmed_at: DateTime<Utc>,
    pub token_mint: String,
    pub token_name: Option<String>,
    pub loss_estimate_sol: f64,
    pub evidence: serde_json::Value,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostLedgerEntry {
    pub id: i64,
    pub trade_id: Option<i64>,
    pub category: CostCategory,
    pub amount_lamports: u64,
    pub amount_usd: rust_decimal::Decimal,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostCategory {
    PriorityFee,
    JitoTip,
    Rent,
    FailedTx,
    SlippageRealized,
    RentReclaimed,
    Withdrawal,
}

impl CostCategory {
    pub fn label(&self) -> &'static str {
        match self {
            CostCategory::PriorityFee => "priority_fee",
            CostCategory::JitoTip => "jito_tip",
            CostCategory::Rent => "rent",
            CostCategory::FailedTx => "failed_tx",
            CostCategory::SlippageRealized => "slippage_realized",
            CostCategory::RentReclaimed => "rent_reclaimed",
            CostCategory::Withdrawal => "withdrawal",
        }
    }
}

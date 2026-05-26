use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use solana_sdk::pubkey::Pubkey;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ThreatLevel {
    Green,   // 0-30
    Yellow,  // 31-59
    Orange,  // 60-79
    Red,     // 80-89
    Critical, // 90+
}

impl ThreatLevel {
    pub fn from_score(score: u8) -> Self {
        match score {
            0..=30 => ThreatLevel::Green,
            31..=59 => ThreatLevel::Yellow,
            60..=79 => ThreatLevel::Orange,
            80..=89 => ThreatLevel::Red,
            _ => ThreatLevel::Critical,
        }
    }

    pub fn color_label(&self) -> &'static str {
        match self {
            ThreatLevel::Green => "green",
            ThreatLevel::Yellow => "yellow",
            ThreatLevel::Orange => "orange",
            ThreatLevel::Red => "red",
            ThreatLevel::Critical => "flashing-red",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreatSignalKind {
    DevWalletActivity,
    TopHolderBehavior,
    LiquidityPoolHealth,
    TxPatternAnalysis,
    BondingCurvePosition,
    ActivityFreeze,
    MetadataSocialDecay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatSignal {
    pub kind: ThreatSignalKind,
    pub description: String,
    pub weight_contribution: u8,
    pub raw_value: f64,
    pub triggered_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThreatAction {
    Hold,
    ReducePosition(f64),    // fraction to sell, e.g. 0.25 = sell 25%
    ImmediateExit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatScore {
    pub position_id: Uuid,
    pub mint: Pubkey,
    pub total: u8,
    pub level: ThreatLevel,
    pub signals: Vec<ThreatSignal>,
    pub recommended_action: ThreatAction,
    pub timestamp: DateTime<Utc>,
}

impl ThreatScore {
    pub fn zero(position_id: Uuid, mint: Pubkey) -> Self {
        Self {
            position_id,
            mint,
            total: 0,
            level: ThreatLevel::Green,
            signals: Vec::new(),
            recommended_action: ThreatAction::Hold,
            timestamp: Utc::now(),
        }
    }

    pub fn is_immediate_exit(&self) -> bool {
        matches!(self.recommended_action, ThreatAction::ImmediateExit)
    }
}

/// An event emitted by the threat engine to position manager and UI
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatEvent {
    pub position_id: Uuid,
    pub mint: Pubkey,
    pub score: ThreatScore,
    pub triggering_signal: ThreatSignal,
    pub price_at_trigger: Option<rust_decimal::Decimal>,
}

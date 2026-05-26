use core_types::{ThreatScore, ThreatSignal, ThreatAction, ThreatLevel};
use core_types::config_types::ActionThresholds;
use uuid::Uuid;
use solana_sdk::pubkey::Pubkey;
use chrono::Utc;

/// Combines all active signals into a single ThreatScore.
/// Every signal's arithmetic is logged for post-trade re-weighting.
pub fn score_signals(
    position_id: Uuid,
    mint: Pubkey,
    signals: Vec<ThreatSignal>,
    thresholds: &ActionThresholds,
) -> ThreatScore {
    let total: u8 = signals.iter()
        .map(|s| s.weight_contribution)
        .fold(0u16, |acc, w| (acc + w as u16).min(100)) as u8;

    // Log full arithmetic for re-weighting analysis
    if !signals.is_empty() {
        tracing::info!(
            position_id = %position_id,
            mint = %mint,
            total_score = total,
            signal_count = signals.len(),
            signals = ?signals.iter().map(|s| format!("{:?}:+{}", s.kind, s.weight_contribution)).collect::<Vec<_>>(),
            "ThreatScore computed"
        );
    }

    let level = ThreatLevel::from_score(total);

    let recommended_action = if total >= thresholds.immediate_exit_score {
        ThreatAction::ImmediateExit
    } else if total >= thresholds.reduce_75_pct_score {
        ThreatAction::ReducePosition(0.75)
    } else if total >= thresholds.reduce_50_pct_score {
        ThreatAction::ReducePosition(0.50)
    } else if total >= thresholds.reduce_25_pct_score {
        ThreatAction::ReducePosition(0.25)
    } else {
        ThreatAction::Hold
    };

    ThreatScore {
        position_id,
        mint,
        total,
        level,
        signals,
        recommended_action,
        timestamp: Utc::now(),
    }
}

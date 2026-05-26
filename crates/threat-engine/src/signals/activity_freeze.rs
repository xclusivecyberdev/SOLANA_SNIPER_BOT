use core_types::{ThreatSignal, ThreatSignalKind};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use core_types::config_types::ActivityFreezeThresholds;
use super::{SignalContext, make_signal};

/// Signal 6 — Activity freeze (NEW, weight: 12)
///
/// No buy or sell movement detected in the pool's SOL reserve for the
/// age-tiered window, AND position is losing. One of the best rug predictors.
pub fn evaluate(
    ctx: &SignalContext,
    last_pool_activity: DateTime<Utc>,
    current_pnl_pct: Decimal,
    thresholds: &ActivityFreezeThresholds,
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();
    let now = Utc::now();
    let secs_frozen = (now - last_pool_activity).num_seconds();
    let position_age_secs = ctx.position_age_secs();

    let freeze_threshold = if position_age_secs < 120 {
        thresholds.young_freeze_seconds as i64
    } else if position_age_secs < 300 {
        thresholds.mid_freeze_seconds as i64
    } else {
        thresholds.old_freeze_seconds as i64
    };

    // Frozen AND losing — primary exit signal
    let is_losing = current_pnl_pct <= Decimal::from(-10);
    if secs_frozen >= freeze_threshold && is_losing {
        signals.push(make_signal(
            ThreatSignalKind::ActivityFreeze,
            format!(
                "Pool frozen for {secs_frozen}s (threshold {freeze_threshold}s) at {current_pnl_pct:.1}% PnL — likely dead"
            ),
            25,
            secs_frozen as f64,
        ));
    }

    // Frozen 1.5× threshold AND below +25% gain — weaker signal
    let extended_threshold = (freeze_threshold as f64 * 1.5) as i64;
    let below_25pct = current_pnl_pct < Decimal::from(25);
    if secs_frozen >= extended_threshold && below_25pct && !is_losing {
        signals.push(make_signal(
            ThreatSignalKind::ActivityFreeze,
            format!(
                "Pool frozen for {secs_frozen}s (1.5× threshold {extended_threshold}s) at {current_pnl_pct:.1}% PnL"
            ),
            20,
            secs_frozen as f64,
        ));
    }

    signals
}

use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use core_types::{Position, ExitReason, config_types::{ExitConfig, ProfitLockFloor}};
use chrono::Utc;

/// Determine what exit action to take based on current price multiplier.
/// Returns (fraction_to_sell, exit_reason) or None if hold.
pub fn evaluate_price_exits(
    position: &Position,
    current_multiplier: Decimal,
    exit_config: &ExitConfig,
) -> Option<(f64, ExitReason)> {
    // Hard stop-loss
    let stop_loss_mult = dec!(1) + exit_config.hard_stop_loss_pct / dec!(100);
    if current_multiplier <= stop_loss_mult {
        return Some((1.0, ExitReason::StopLoss));
    }

    // Safety floor lock: once +25% peak seen, never sell below +20%
    if position.safety_floor_active {
        let floor_mult = dec!(1) + exit_config.safety_floor_level_pct / dec!(100);
        if current_multiplier < floor_mult {
            return Some((1.0, ExitReason::TakeProfit));
        }
    }

    // Profit-lock floors: highest activated floor takes precedence
    let active_floor = active_profit_lock_floor(
        position.peak_multiplier,
        &exit_config.profit_lock_floors,
    );
    if let Some(floor_pct) = active_floor {
        let floor_mult = dec!(1) + floor_pct / dec!(100);
        if current_multiplier <= floor_mult {
            return Some((1.0, ExitReason::TakeProfit));
        }
    }

    // Laddered take-profit tiers
    for (i, tier) in position.tp_tiers.iter().enumerate() {
        if !tier.executed && current_multiplier >= tier.trigger_multiplier {
            let fraction = tier.sell_pct.to_string().parse::<f64>().unwrap_or(0.25);
            return Some((fraction, ExitReason::TakeProfit));
        }
    }

    // Time-based exit: stagnant position
    evaluate_time_exit(position, current_multiplier, exit_config)
}

fn active_profit_lock_floor(
    peak_multiplier: Decimal,
    floors: &[ProfitLockFloor],
) -> Option<Decimal> {
    let peak_pct = (peak_multiplier - dec!(1)) * dec!(100);
    floors.iter()
        .filter(|f| peak_pct >= f.peak_trigger_pct)
        .max_by_key(|f| f.floor_pct.mantissa())
        .map(|f| f.floor_pct)
}

fn evaluate_time_exit(
    position: &Position,
    current_multiplier: Decimal,
    cfg: &ExitConfig,
) -> Option<(f64, ExitReason)> {
    let age_minutes = (Utc::now() - position.opened_at).num_minutes();
    if age_minutes < cfg.time_based_exit_minutes as i64 {
        return None;
    }

    let pnl_pct = (current_multiplier - dec!(1)) * dec!(100);
    let min_pct = cfg.time_based_exit_min_pnl_pct;
    let max_pct = cfg.time_based_exit_max_pnl_pct;

    if pnl_pct >= min_pct && pnl_pct <= max_pct {
        Some((1.0, ExitReason::TimeBased))
    } else {
        None
    }
}

/// Update peak multiplier and activate safety floor / profit-lock floors
pub fn update_peak_and_floors(
    position: &mut Position,
    current_multiplier: Decimal,
    cfg: &ExitConfig,
) {
    if current_multiplier > position.peak_multiplier {
        position.peak_multiplier = current_multiplier;
    }

    // Activate safety floor once peak >= +25%
    let safety_activation = dec!(1) + cfg.safety_floor_activation_pct / dec!(100);
    if position.peak_multiplier >= safety_activation && !position.safety_floor_active {
        position.safety_floor_active = true;
        tracing::info!(
            position_id = %position.id,
            peak = %position.peak_multiplier,
            "Safety floor activated"
        );
    }

    // Set highest applicable profit-lock floor
    let peak_pct = (position.peak_multiplier - dec!(1)) * dec!(100);
    let best_floor = cfg.profit_lock_floors.iter()
        .filter(|f| peak_pct >= f.peak_trigger_pct)
        .max_by_key(|f| f.floor_pct.mantissa())
        .map(|f| f.floor_pct);

    if best_floor != position.profit_lock_floor {
        position.profit_lock_floor = best_floor;
        if let Some(floor) = best_floor {
            tracing::info!(
                position_id = %position.id,
                peak_pct = %peak_pct,
                floor_pct = %floor,
                "Profit-lock floor updated"
            );
        }
    }
}

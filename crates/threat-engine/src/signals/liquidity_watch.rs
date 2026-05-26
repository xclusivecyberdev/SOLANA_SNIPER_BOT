use core_types::{ThreatSignal, ThreatSignalKind, LiquidityChangeEvent};
use super::{SignalContext, make_signal};

/// Signal 3 — Liquidity pool health (weight: 20)
pub fn evaluate(
    ctx: &SignalContext,
    event: &LiquidityChangeEvent,
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();
    let lp_sol_at_entry = ctx.entry_lp_sol as f64;
    let current_sol = event.new_sol_reserves as f64;

    if lp_sol_at_entry == 0.0 { return signals; }

    // LP removal tx detected
    if event.is_removal {
        signals.push(make_signal(
            ThreatSignalKind::LiquidityPoolHealth,
            format!(
                "LP removal transaction detected — {:.4} SOL removed",
                event.sol_delta.abs() as f64 / 1e9
            ),
            45,
            event.sol_delta as f64,
        ));
        return signals;
    }

    // Calculate drop from entry snapshot
    let drop_from_entry_pct = (lp_sol_at_entry - current_sol) / lp_sol_at_entry * 100.0;

    if drop_from_entry_pct >= 30.0 {
        signals.push(make_signal(
            ThreatSignalKind::LiquidityPoolHealth,
            format!("LP SOL reserves dropped {drop_from_entry_pct:.1}% from entry snapshot — IMMEDIATE EXIT"),
            40,
            drop_from_entry_pct,
        ));
    } else {
        // Single-slot drop calculation
        let slot_drop_pct = if event.sol_delta < 0 {
            let drop = event.sol_delta.unsigned_abs() as f64;
            let prev_sol = current_sol + event.sol_delta.abs() as f64;
            if prev_sol > 0.0 { drop / prev_sol * 100.0 } else { 0.0 }
        } else {
            0.0
        };

        if slot_drop_pct >= 15.0 {
            signals.push(make_signal(
                ThreatSignalKind::LiquidityPoolHealth,
                format!("LP SOL reserves dropped {slot_drop_pct:.1}% in single slot"),
                25,
                slot_drop_pct,
            ));
        }
    }

    signals
}

/// Pool account owner changed — critical signal
pub fn check_owner_change() -> ThreatSignal {
    make_signal(
        ThreatSignalKind::LiquidityPoolHealth,
        "Pool account owner changed — possible upgrade rug".to_string(),
        50,
        1.0,
    )
}

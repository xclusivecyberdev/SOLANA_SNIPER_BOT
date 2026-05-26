use core_types::{ThreatSignal, ThreatSignalKind, SwapEvent};
use chrono::{DateTime, Utc};
use solana_sdk::pubkey::Pubkey;
use super::{SignalContext, make_signal};

/// Signal 2 — Top holder behavior (weight: 25)
pub fn evaluate(
    ctx: &SignalContext,
    recent_swaps: &[(DateTime<Utc>, SwapEvent)],
    weights: u8,
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();

    // Check for top-holder sells
    let top_holder_sells: Vec<_> = recent_swaps.iter()
        .filter(|(_, swap)| {
            !swap.is_buy
                && swap.mint == ctx.mint
                && ctx.top_holders.contains(&swap.user)
        })
        .collect();

    if top_holder_sells.is_empty() {
        return signals;
    }

    // Single top-holder sold >10% of their position in one tx
    for (_, swap) in &top_holder_sells {
        let sell_pct = (swap.token_amount as f64 / 1e9) * 100.0;
        if sell_pct > 10.0 {
            signals.push(make_signal(
                ThreatSignalKind::TopHolderBehavior,
                format!(
                    "Top holder {} sold {sell_pct:.1}% of their position",
                    swap.user
                ),
                20,
                sell_pct,
            ));
        }
    }

    // Coordinated dump: ≥2 top holders sell within 3 slots
    if top_holder_sells.len() >= 2 {
        let first_slot = top_holder_sells.first().map(|(_, s)| s.slot).unwrap_or(0);
        let last_slot = top_holder_sells.last().map(|(_, s)| s.slot).unwrap_or(0);
        if last_slot.saturating_sub(first_slot) <= 3 {
            signals.push(make_signal(
                ThreatSignalKind::TopHolderBehavior,
                format!(
                    "Coordinated dump: {} top holders sold within 3 slots",
                    top_holder_sells.len()
                ),
                35,
                top_holder_sells.len() as f64,
            ));
        }
    }

    signals
}

/// New wallet acquired >5% of supply within 60s of entry — whale accumulation risk
pub fn check_whale_entry(
    new_holder: &Pubkey,
    supply_pct: f64,
    secs_since_entry: i64,
) -> Option<ThreatSignal> {
    if supply_pct > 5.0 && secs_since_entry <= 60 {
        Some(make_signal(
            ThreatSignalKind::TopHolderBehavior,
            format!(
                "New wallet {new_holder} acquired {supply_pct:.1}% of supply {secs_since_entry}s after entry"
            ),
            15,
            supply_pct,
        ))
    } else {
        None
    }
}

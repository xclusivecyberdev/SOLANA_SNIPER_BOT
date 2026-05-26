use core_types::{ThreatSignal, ThreatSignalKind, SwapEvent};
use chrono::{DateTime, Utc};
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use super::{SignalContext, make_signal};

/// Signal 4 — Transaction pattern analysis (weight: 15)
pub fn evaluate(
    ctx: &SignalContext,
    recent_swaps: &[(DateTime<Utc>, SwapEvent)],
    weights: u8,
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();
    let now = Utc::now();

    // 30-second rolling window
    let window_30s: Vec<_> = recent_swaps.iter()
        .filter(|(ts, _)| (now - *ts).num_seconds() <= 30)
        .collect();

    if window_30s.is_empty() { return signals; }

    let sells = window_30s.iter().filter(|(_, s)| !s.is_buy && s.mint == ctx.mint).count();
    let buys = window_30s.iter().filter(|(_, s)| s.is_buy && s.mint == ctx.mint).count();

    // Sell/buy ratio > 3:1 over 30s
    if buys > 0 && sells as f64 / buys as f64 > 3.0 {
        signals.push(make_signal(
            ThreatSignalKind::TxPatternAnalysis,
            format!("Sell/buy ratio {sells}/{buys} = {:.1}x in 30s window", sells as f64 / buys as f64),
            15,
            sells as f64 / buys as f64,
        ));
    }

    // ≥3 unique wallets selling in consecutive slots
    let seller_slots: HashMap<u64, Vec<Pubkey>> = window_30s.iter()
        .filter(|(_, s)| !s.is_buy && s.mint == ctx.mint)
        .fold(HashMap::new(), |mut acc, (_, s)| {
            acc.entry(s.slot).or_default().push(s.user);
            acc
        });

    for (slot, sellers) in &seller_slots {
        let unique: std::collections::HashSet<_> = sellers.iter().collect();
        if unique.len() >= 3 {
            signals.push(make_signal(
                ThreatSignalKind::TxPatternAnalysis,
                format!("{} unique sellers in slot {} — coordinated dump", unique.len(), slot),
                30,
                unique.len() as f64,
            ));
        }
    }

    // Single sell moved price >20% — check for whale dump
    for (_, swap) in recent_swaps.iter().rev().take(10) {
        if !swap.is_buy && swap.mint == ctx.mint && !ctx.entry_sol_price.is_zero() {
            let price_move = (swap.price_sol - ctx.entry_sol_price).abs() / ctx.entry_sol_price;
            let pct = price_move.to_string().parse::<f64>().unwrap_or(0.0) * 100.0;
            if pct > 20.0 {
                signals.push(make_signal(
                    ThreatSignalKind::TxPatternAnalysis,
                    format!("Single sell moved price {pct:.1}% — whale dump"),
                    25,
                    pct,
                ));
                break;
            }
        }
    }

    signals
}

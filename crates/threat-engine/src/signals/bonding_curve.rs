use core_types::{ThreatSignal, ThreatSignalKind};
use rust_decimal::Decimal;
use chrono::{DateTime, Utc};
use super::{SignalContext, make_signal};

/// Signal 5 — Bonding curve position (Pump.fun only, weight: 10)
pub fn evaluate(
    ctx: &SignalContext,
    current_pct: Decimal,
    last_buy_at: Option<DateTime<Utc>>,
    fill_rate_history: &[(DateTime<Utc>, Decimal)],
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();
    let now = Utc::now();

    // >90% filled but no buy in last 60s
    if current_pct > Decimal::from(90) {
        let stale = last_buy_at.map(|t| (now - t).num_seconds() > 60).unwrap_or(true);
        if stale {
            signals.push(make_signal(
                ThreatSignalKind::BondingCurvePosition,
                format!("Bonding curve {current_pct:.1}% filled but no buy in 60s"),
                10,
                current_pct.to_string().parse::<f64>().unwrap_or(0.0),
            ));
        }
    }

    // Fill rate slowed dramatically
    if fill_rate_history.len() >= 2 {
        let recent = fill_rate_history.windows(2).last();
        if let Some([prev, curr]) = recent {
            let prev_rate = (curr.1 - prev.1) / Decimal::from(((curr.0 - prev.0).num_seconds().max(1)) as u32);
            if !prev_rate.is_zero() && fill_rate_history.len() >= 4 {
                let older = &fill_rate_history[fill_rate_history.len() - 4..];
                let avg_rate = older.windows(2)
                    .map(|w| (w[1].1 - w[0].1) / Decimal::from(((w[1].0 - w[0].0).num_seconds().max(1)) as u32))
                    .sum::<Decimal>() / Decimal::from(3u32);

                if avg_rate > Decimal::ZERO && prev_rate < avg_rate / Decimal::from(2u32) {
                    signals.push(make_signal(
                        ThreatSignalKind::BondingCurvePosition,
                        "Bonding curve fill rate dramatically slowed".to_string(),
                        8,
                        prev_rate.to_string().parse::<f64>().unwrap_or(0.0),
                    ));
                }
            }
        }
    }

    signals
}

/// Single wallet filling >20% of curve in one block
pub fn check_whale_fill(
    wallet: &solana_sdk::pubkey::Pubkey,
    fill_pct: f64,
) -> Option<ThreatSignal> {
    if fill_pct > 20.0 {
        Some(make_signal(
            ThreatSignalKind::BondingCurvePosition,
            format!("Wallet {wallet} filled {fill_pct:.1}% of bonding curve in one block"),
            20,
            fill_pct,
        ))
    } else {
        None
    }
}

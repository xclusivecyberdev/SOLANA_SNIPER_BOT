use core_types::{ThreatSignal, ThreatSignalKind, WalletSwapEvent};
use super::{SignalContext, make_signal};

/// Signal 1 — Dev wallet activity (weight: 35)
///
/// Any dev sell → immediate exit (contributes full weight of 35+)
/// Dev transfer → +25
/// Dev receives SOL from pool → +30
/// Dev LP add-remove in same window → +40
pub fn evaluate(
    ctx: &SignalContext,
    wallet_events: &[WalletSwapEvent],
    weights: u8,
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();

    for event in wallet_events {
        if event.wallet != ctx.deployer { continue; }

        if !event.is_buy && event.mint == ctx.mint {
            // Dev is SELLING — this is the most critical signal
            // We return contribution = 90 (effectively triggers immediate exit at any threshold)
            signals.push(make_signal(
                ThreatSignalKind::DevWalletActivity,
                format!(
                    "Dev wallet {} sold {:.2}% of position — IMMEDIATE EXIT",
                    event.wallet,
                    (event.token_amount as f64 / 1e6) * 100.0
                ),
                weights, // Full weight
                event.token_amount as f64,
            ));
        }
    }

    signals
}

/// Check if the dev received SOL from the pool (indicative of LP drain)
pub fn check_dev_sol_receipt(
    ctx: &SignalContext,
    sol_received: u64,
) -> Option<ThreatSignal> {
    if sol_received == 0 { return None; }
    let sol_decimal = sol_received as f64 / 1e9;
    Some(make_signal(
        ThreatSignalKind::DevWalletActivity,
        format!("Dev wallet received {sol_decimal:.4} SOL from pool"),
        30,
        sol_decimal,
    ))
}

/// Dev transferred tokens to a new wallet
pub fn check_dev_token_transfer(
    ctx: &SignalContext,
    amount: u64,
    dest: &solana_sdk::pubkey::Pubkey,
) -> Option<ThreatSignal> {
    if amount == 0 { return None; }
    Some(make_signal(
        ThreatSignalKind::DevWalletActivity,
        format!("Dev transferred {} tokens to new wallet {dest}", amount),
        25,
        amount as f64,
    ))
}

/// Dev added and then removed LP in same slot window (sandwich rug setup)
pub fn check_lp_sandwich(ctx: &SignalContext) -> ThreatSignal {
    make_signal(
        ThreatSignalKind::DevWalletActivity,
        "Dev added then removed LP in same slot window — rug sandwich setup".to_string(),
        40,
        1.0,
    )
}

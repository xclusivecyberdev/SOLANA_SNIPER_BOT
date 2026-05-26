use tokio::sync::mpsc;
use rust_decimal::Decimal;
use core_types::{ChainEvent, SwapEvent, BuyIntent, Program, StrategySource};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;

const MIN_CURVE_PCT: f64 = 85.0;
const MAX_CURVE_PCT: f64 = 95.0;

/// Strategy: late bonding-curve entries (85–95% filled)
/// Separate risk envelope — the remaining 5-15% to migration may produce 2-10x quickly.
pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("pump_late_curve strategy started");

    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::Swap(swap) = event {
            if swap.program == Program::PumpFun {
                if let Some(bc_pct) = swap.bonding_curve_pct {
                    let pct = bc_pct.to_string().parse::<f64>().unwrap_or(0.0);
                    if pct >= MIN_CURVE_PCT && pct <= MAX_CURVE_PCT {
                        let ctx = ctx.clone();
                        tokio::spawn(async move {
                            handle_late_curve(ctx, swap, bc_pct).await;
                        });
                    }
                }
            }
        }
    }
}

async fn handle_late_curve(ctx: StrategyContext, swap: SwapEvent, bc_pct: Decimal) {
    let cfg = ctx.config.read().await;
    if !cfg.strategies.pump_late_curve.enabled { return; }
    let target_usd = cfg.strategies.pump_late_curve.position_size_usd;
    drop(cfg);

    ctx.log.opportunity(format!(
        "LATE CURVE: mint={} bc={:.1}%",
        swap.mint, bc_pct,
    ));

    let pool_info = PoolInfo {
        mint: swap.mint,
        pool: swap.pool,
        mint_authority: None,
        freeze_authority: None,
        lp_sol_reserves: swap.new_virtual_sol_reserves.unwrap_or(0),
        lp_token_reserves: swap.new_virtual_token_reserves.unwrap_or(0),
        lp_is_burned: true,
        lp_is_locked: false,
        bonding_curve_pct: Some(bc_pct),
        top10_holder_pct: Decimal::ZERO,
        deployer: solana_sdk::pubkey::Pubkey::default(),
        deployer_sol_balance: 0,
        deployer_token_holdings_pct: Decimal::ZERO,
        token_name: None,
        token_symbol: None,
        metadata_uri: None,
        unique_buyers_last_2min: 0,
        token_age_secs: 0,
    };

    let intent = BuyIntent {
        mint: swap.mint,
        pool: swap.pool,
        program: Program::PumpFun,
        strategy: StrategySource::PumpLateCurve,
        target_usd,
        trigger_event_slot: swap.slot,
        trigger_event_signature: swap.signature.clone(),
        bypass_discretionary: false,
        token_name: None,
        token_symbol: None,
    };

    if let Ok(position) = try_buy(&ctx, intent, &pool_info).await {
        let (_, threat_rx) = mpsc::channel(256);
        let (_, price_rx) = mpsc::channel(256);
        spawn_position(&ctx, position, threat_rx, price_rx);
    }
}

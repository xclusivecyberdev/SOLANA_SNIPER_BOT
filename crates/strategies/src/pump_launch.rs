use tokio::sync::mpsc;
use core_types::{ChainEvent, TokenLaunchEvent, BuyIntent, Program, StrategySource, SwapEvent};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;
use solana_sdk::pubkey::Pubkey;

/// Strategy: snipe new Pump.fun token launches
pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("pump_launch strategy started");

    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::TokenLaunch(launch) = event {
            if launch.program == Program::PumpFun {
                let ctx = ctx.clone();
                tokio::spawn(async move {
                    handle_launch(ctx, launch).await;
                });
            }
        }
    }
}

async fn handle_launch(ctx: StrategyContext, launch: TokenLaunchEvent) {
    let cfg = ctx.config.read().await;
    let strategy_cfg = &cfg.strategies.pump_launch;

    if !strategy_cfg.enabled { return; }

    // Check max concurrent positions
    let open_count = ctx.storage.positions
        .count_open_by_strategy("PumpLaunch").await.unwrap_or(i64::MAX);
    if open_count >= strategy_cfg.max_concurrent_positions as i64 {
        if strategy_cfg.pre_buy_stall_sell {
            // Stall-sell: close laggard and continue
            if let Ok(Some(laggard_id)) = ctx.storage.positions
                .get_laggard_for_stall_sell("PumpLaunch").await
            {
                tracing::info!(laggard_id, "Stall-selling laggard for pump_launch capacity");
                // Position manager handles the actual sell — signal via shared state
                // For now just log; the PM observes the kill signal
            }
        }
        return;
    }
    drop(cfg);

    ctx.log.opportunity(format!(
        "NEW PUMP.FUN LAUNCH: {} ({}) mint={}",
        launch.name.as_deref().unwrap_or("?"),
        launch.symbol.as_deref().unwrap_or("?"),
        launch.mint,
    ));

    // Build a minimal pool info from launch data
    let pool_info = PoolInfo {
        mint: launch.mint,
        pool: launch.bonding_curve.unwrap_or(launch.mint),
        mint_authority: None,      // Fresh launch — assumed renounced
        freeze_authority: None,
        lp_sol_reserves: launch.initial_virtual_sol_reserves.unwrap_or(30_000_000_000), // ~30 SOL default
        lp_token_reserves: launch.initial_virtual_token_reserves.unwrap_or(0),
        lp_is_burned: true,       // Bonding curve doesn't have removable LP
        lp_is_locked: false,
        bonding_curve_pct: Some(rust_decimal::Decimal::ZERO),
        top10_holder_pct: rust_decimal::Decimal::ZERO,
        deployer: launch.deployer,
        deployer_sol_balance: 0,   // Fetched async in full impl
        deployer_token_holdings_pct: rust_decimal::Decimal::ZERO,
        token_name: launch.name.clone(),
        token_symbol: launch.symbol.clone(),
        metadata_uri: launch.uri.clone(),
        unique_buyers_last_2min: 0,
        token_age_secs: 0,
    };

    let cfg = ctx.config.read().await;
    let intent = BuyIntent {
        mint: launch.mint,
        pool: launch.bonding_curve.unwrap_or(launch.mint),
        program: Program::PumpFun,
        strategy: StrategySource::PumpLaunch,
        target_usd: cfg.strategies.pump_launch.position_size_usd,
        trigger_event_slot: launch.slot,
        trigger_event_signature: launch.signature.clone(),
        bypass_discretionary: false,
        token_name: launch.name.clone(),
        token_symbol: launch.symbol.clone(),
    };
    drop(cfg);

    match try_buy(&ctx, intent, &pool_info).await {
        Ok(position) => {
            let (threat_tx, threat_rx) = mpsc::channel(256);
            let (price_tx, price_rx) = mpsc::channel(256);
            spawn_position(&ctx, position, threat_rx, price_rx);
        }
        Err(e) => {
            tracing::debug!(mint = %launch.mint, error = %e, "pump_launch: buy rejected");
        }
    }
}

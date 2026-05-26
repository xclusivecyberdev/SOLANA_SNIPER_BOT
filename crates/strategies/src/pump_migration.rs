use tokio::sync::mpsc;
use core_types::{ChainEvent, MigrationEvent, BuyIntent, Program, StrategySource};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;

/// Strategy: snipe Pump.fun → PumpSwap/Raydium migrations
pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("pump_migration strategy started");

    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::Migration(migration) = event {
            let ctx = ctx.clone();
            tokio::spawn(async move {
                handle_migration(ctx, migration).await;
            });
        }
    }
}

async fn handle_migration(ctx: StrategyContext, migration: MigrationEvent) {
    let cfg = ctx.config.read().await;
    if !cfg.strategies.pump_migration.enabled { return; }
    let target_usd = cfg.strategies.pump_migration.position_size_usd;
    let max_concurrent = cfg.strategies.pump_migration.max_concurrent_positions;
    drop(cfg);

    let open_count = ctx.storage.positions
        .count_open_by_strategy("PumpMigration").await.unwrap_or(i64::MAX);
    if open_count >= max_concurrent as i64 { return; }

    ctx.log.opportunity(format!(
        "PUMP MIGRATION: mint={} lp={}SOL burned={}",
        migration.mint,
        migration.liquidity_sol as f64 / 1e9,
        migration.is_lp_burned,
    ));

    let pool = migration.dest_pool.unwrap_or(migration.source_pool);
    let pool_info = PoolInfo {
        mint: migration.mint,
        pool,
        mint_authority: None,
        freeze_authority: None,
        lp_sol_reserves: migration.liquidity_sol,
        lp_token_reserves: migration.liquidity_token,
        lp_is_burned: migration.is_lp_burned,
        lp_is_locked: migration.is_lp_locked,
        bonding_curve_pct: Some(rust_decimal::Decimal::from(100)),
        top10_holder_pct: rust_decimal::Decimal::ZERO,
        deployer: migration.deployer,
        deployer_sol_balance: 0,
        deployer_token_holdings_pct: rust_decimal::Decimal::ZERO,
        token_name: None,
        token_symbol: None,
        metadata_uri: None,
        unique_buyers_last_2min: 0,
        token_age_secs: 0,
    };

    let cfg = ctx.config.read().await;
    let intent = BuyIntent {
        mint: migration.mint,
        pool,
        program: Program::PumpSwap,
        strategy: StrategySource::PumpMigration,
        target_usd,
        trigger_event_slot: migration.slot,
        trigger_event_signature: migration.signature.clone(),
        bypass_discretionary: false,
        token_name: None,
        token_symbol: None,
    };
    drop(cfg);

    if let Ok(position) = try_buy(&ctx, intent, &pool_info).await {
        let (_, threat_rx) = mpsc::channel(256);
        let (_, price_rx) = mpsc::channel(256);
        spawn_position(&ctx, position, threat_rx, price_rx);
    }
}

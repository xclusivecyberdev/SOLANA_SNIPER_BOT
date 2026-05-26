use tokio::sync::mpsc;
use core_types::{ChainEvent, RaydiumPoolCreatedEvent, BuyIntent, Program, StrategySource};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;
use rust_decimal::Decimal;

/// Snipe new Raydium AMM pools (initialize2 detection)
pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("raydium_new_pool strategy started");
    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::RaydiumPool(pool_event) = event {
            let ctx = ctx.clone();
            tokio::spawn(async move { handle(ctx, pool_event).await; });
        }
    }
}

async fn handle(ctx: StrategyContext, pool_event: RaydiumPoolCreatedEvent) {
    let cfg = ctx.config.read().await;
    if !cfg.strategies.raydium_new_pool.enabled { return; }
    let target_usd = cfg.strategies.raydium_new_pool.position_size_usd;
    drop(cfg);

    // Identify which mint is the token (non-WSOL)
    const WSOL: &str = "So11111111111111111111111111111111111111112";
    let wsol_addr = WSOL.parse::<solana_sdk::pubkey::Pubkey>().unwrap();

    let (token_mint, sol_reserves, token_reserves) = if pool_event.mint_a == wsol_addr {
        (pool_event.mint_b, pool_event.initial_liquidity_a, pool_event.initial_liquidity_b)
    } else if pool_event.mint_b == wsol_addr {
        (pool_event.mint_a, pool_event.initial_liquidity_b, pool_event.initial_liquidity_a)
    } else {
        // Neither is WSOL — not a SOL pair, skip
        return;
    };

    ctx.log.opportunity(format!(
        "RAYDIUM NEW POOL: mint={} lp={:.2}SOL",
        token_mint, sol_reserves as f64 / 1e9
    ));

    let pool_info = PoolInfo {
        mint: token_mint,
        pool: pool_event.pool,
        mint_authority: None,
        freeze_authority: None,
        lp_sol_reserves: sol_reserves,
        lp_token_reserves: token_reserves,
        lp_is_burned: false,
        lp_is_locked: false,
        bonding_curve_pct: None,
        top10_holder_pct: Decimal::ZERO,
        deployer: pool_event.deployer,
        deployer_sol_balance: 0,
        deployer_token_holdings_pct: Decimal::ZERO,
        token_name: None,
        token_symbol: None,
        metadata_uri: None,
        unique_buyers_last_2min: 0,
        token_age_secs: 0,
    };

    let intent = BuyIntent {
        mint: token_mint,
        pool: pool_event.pool,
        program: Program::Raydium,
        strategy: StrategySource::RaydiumNewPool,
        target_usd,
        trigger_event_slot: pool_event.slot,
        trigger_event_signature: pool_event.signature,
        bypass_discretionary: false,
        token_name: None,
        token_symbol: None,
    };

    if let Ok(pos) = try_buy(&ctx, intent, &pool_info).await {
        let (_, tr) = mpsc::channel(256);
        let (_, pr) = mpsc::channel(256);
        spawn_position(&ctx, pos, tr, pr);
    }
}

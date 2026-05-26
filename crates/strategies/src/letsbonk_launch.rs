use tokio::sync::mpsc;
use core_types::{ChainEvent, TokenLaunchEvent, BuyIntent, Program, StrategySource};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;
use rust_decimal::Decimal;

pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("letsbonk_launch strategy started");
    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::TokenLaunch(launch) = event {
            if launch.program == Program::LetsBonk {
                let ctx = ctx.clone();
                tokio::spawn(async move { handle(ctx, launch).await; });
            }
        }
    }
}

async fn handle(ctx: StrategyContext, launch: TokenLaunchEvent) {
    let cfg = ctx.config.read().await;
    if !cfg.strategies.letsbonk_launch.enabled { return; }
    let target_usd = cfg.strategies.letsbonk_launch.position_size_usd;
    drop(cfg);

    ctx.log.opportunity(format!("LETSBONK LAUNCH: mint={}", launch.mint));

    let pool_info = PoolInfo {
        mint: launch.mint,
        pool: launch.bonding_curve.unwrap_or(launch.mint),
        mint_authority: None,
        freeze_authority: None,
        lp_sol_reserves: 0,
        lp_token_reserves: 0,
        lp_is_burned: true,
        lp_is_locked: false,
        bonding_curve_pct: Some(Decimal::ZERO),
        top10_holder_pct: Decimal::ZERO,
        deployer: launch.deployer,
        deployer_sol_balance: 0,
        deployer_token_holdings_pct: Decimal::ZERO,
        token_name: launch.name.clone(),
        token_symbol: launch.symbol.clone(),
        metadata_uri: launch.uri.clone(),
        unique_buyers_last_2min: 0,
        token_age_secs: 0,
    };

    let intent = BuyIntent {
        mint: launch.mint,
        pool: launch.bonding_curve.unwrap_or(launch.mint),
        program: Program::LetsBonk,
        strategy: StrategySource::LetsBonkLaunch,
        target_usd,
        trigger_event_slot: launch.slot,
        trigger_event_signature: launch.signature,
        bypass_discretionary: false,
        token_name: launch.name,
        token_symbol: launch.symbol,
    };

    if let Ok(pos) = try_buy(&ctx, intent, &pool_info).await {
        let (_, tr) = mpsc::channel(256);
        let (_, pr) = mpsc::channel(256);
        spawn_position(&ctx, pos, tr, pr);
    }
}

use tokio::sync::mpsc;
use chrono::Utc;
use core_types::{ChainEvent, WalletSwapEvent, BuyIntent, Program, StrategySource};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;
use rust_decimal::Decimal;

/// Strategy: copy-trade watched wallets
pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("wallet_copy strategy started");
    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::WalletSwap(ws) = event {
            if ws.is_buy {
                let ctx = ctx.clone();
                tokio::spawn(async move { handle_copy(ctx, ws).await; });
            }
        }
    }
}

async fn handle_copy(ctx: StrategyContext, ws: WalletSwapEvent) {
    let cfg = ctx.config.read().await;
    if !cfg.strategies.wallet_copy.enabled { return; }
    drop(cfg);

    // Look up wallet config
    let wallets = ctx.storage.wallets.list().await.unwrap_or_default();
    let wallet_str = ws.wallet.to_string();
    let wallet_cfg = wallets.iter().find(|w| {
        w["address"].as_str().unwrap_or("") == wallet_str
            && !w["is_conviction"].as_bool().unwrap_or(false)
    });

    if wallet_cfg.is_none() { return; }

    // Check staleness
    let age_ms = (Utc::now() - ws.timestamp).num_milliseconds();
    let max_stale = wallet_cfg
        .and_then(|w| w["max_stale_ms"].as_i64())
        .unwrap_or(30_000);

    if age_ms > max_stale {
        tracing::debug!(wallet = %ws.wallet, age_ms, "Copy-trade signal too stale, skipping");
        return;
    }

    ctx.log.opportunity(format!(
        "COPY TRADE: wallet={} mint={} {}SOL",
        ws.wallet, ws.mint, ws.sol_amount as f64 / 1e9,
    ));

    let pool_info = PoolInfo {
        mint: ws.mint,
        pool: ws.pool,
        mint_authority: None,
        freeze_authority: None,
        lp_sol_reserves: 0,
        lp_token_reserves: 0,
        lp_is_burned: false,
        lp_is_locked: false,
        bonding_curve_pct: None,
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

    let cfg = ctx.config.read().await;
    let target_usd = cfg.strategies.wallet_copy.position_size_usd;
    drop(cfg);

    let intent = BuyIntent {
        mint: ws.mint,
        pool: ws.pool,
        program: ws.program,
        strategy: StrategySource::WalletCopy,
        target_usd,
        trigger_event_slot: ws.slot,
        trigger_event_signature: ws.signature,
        bypass_discretionary: false,
        token_name: None,
        token_symbol: None,
    };

    if let Ok(pos) = try_buy(&ctx, intent, &pool_info).await {
        let _ = ctx.storage.wallets.increment_hit(&wallet_str, false).await;
        let (_, tr) = mpsc::channel(256);
        let (_, pr) = mpsc::channel(256);
        spawn_position(&ctx, pos, tr, pr);
    }
}

use tokio::sync::mpsc;
use chrono::Utc;
use core_types::{ChainEvent, WalletSwapEvent, BuyIntent, Program, StrategySource};
use crate::common::{StrategyContext, try_buy, spawn_position};
use safety::PoolInfo;
use rust_decimal::Decimal;

/// Strategy: pre-vetted wallet bypass
/// Bypasses discretionary safety checks (4, 6, 8, 9, 11, 12).
/// NEVER bypasses non-negotiables (1, 2, 3, 5, 13).
/// Queues at priority -1 (processed before standard signals).
pub async fn run(ctx: StrategyContext, mut event_rx: mpsc::Receiver<ChainEvent>) {
    tracing::info!("conviction strategy started");
    while let Some(event) = event_rx.recv().await {
        if let ChainEvent::WalletSwap(ws) = event {
            if ws.is_buy {
                let ctx = ctx.clone();
                tokio::spawn(async move { handle_conviction(ctx, ws).await; });
            }
        }
    }
}

async fn handle_conviction(ctx: StrategyContext, ws: WalletSwapEvent) {
    let cfg = ctx.config.read().await;
    if !cfg.strategies.conviction.enabled { return; }
    drop(cfg);

    // Only process wallets on the conviction list
    let conviction_addrs = ctx.storage.wallets
        .get_conviction_addresses().await.unwrap_or_default();
    let wallet_str = ws.wallet.to_string();
    if !conviction_addrs.contains(&wallet_str) { return; }

    let age_ms = (Utc::now() - ws.timestamp).num_milliseconds();
    if age_ms > 30_000 {
        tracing::debug!(wallet = %ws.wallet, "Conviction signal stale, skipping");
        return;
    }

    ctx.log.opportunity(format!(
        "CONVICTION BUY: wallet={} mint={} (BYPASSING DISCRETIONARY CHECKS)",
        ws.wallet, ws.mint,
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
    let target_usd = cfg.strategies.conviction.position_size_usd;
    drop(cfg);

    let intent = BuyIntent {
        mint: ws.mint,
        pool: ws.pool,
        program: ws.program,
        strategy: StrategySource::Conviction,
        target_usd,
        trigger_event_slot: ws.slot,
        trigger_event_signature: ws.signature,
        bypass_discretionary: true, // ← The key flag
        token_name: None,
        token_symbol: None,
    };

    if let Ok(pos) = try_buy(&ctx, intent, &pool_info).await {
        let (_, tr) = mpsc::channel(256);
        let (_, pr) = mpsc::channel(256);
        spawn_position(&ctx, pos, tr, pr);
    }
}

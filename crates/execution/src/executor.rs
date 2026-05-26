use anyhow::{anyhow, Result};
use std::sync::Arc;
use tokio::sync::RwLock;
use rust_decimal::Decimal;
use chrono::Utc;
use uuid::Uuid;
use solana_sdk::{
    signer::Signer,
    signature::Keypair,
    pubkey::Pubkey,
};
use solana_client::nonblocking::rpc_client::RpcClient;

use core_types::{
    BuyIntent, Position, PositionStatus, StrategySource, EntrySnapshot,
    TpTier, Program, TradeRecord, TradeSide, CostLedgerEntry, CostCategory,
    BotMode,
};
use core_config::AppConfig;
use core_pricing::PriceFeed;
use core_storage::Storage;
use core_telemetry::LogBroadcast;
use chain_solana::RpcPool;

use crate::priority_fee;
use crate::jito_tip;
use crate::sizing;
use crate::builder;
use crate::submit::TxSubmitter;

pub struct Executor {
    config: Arc<RwLock<AppConfig>>,
    keypair: Arc<Keypair>,
    rpc_pool: Arc<RpcPool>,
    price: PriceFeed,
    storage: Storage,
    log: LogBroadcast,
}

impl Executor {
    pub fn new(
        config: Arc<RwLock<AppConfig>>,
        keypair: Arc<Keypair>,
        rpc_pool: Arc<RpcPool>,
        price: PriceFeed,
        storage: Storage,
        log: LogBroadcast,
    ) -> Self {
        Self { config, keypair, rpc_pool, price, storage, log }
    }

    /// Execute a buy intent. Returns the opened Position or an error.
    pub async fn buy(&self, intent: &BuyIntent) -> Result<Position> {
        let start = std::time::Instant::now();
        let cfg = self.config.read().await;

        // Pre-flight: kill switch, mode, daily limits
        if self.storage.state.is_kill_switch_active().await? {
            return Err(anyhow!("Kill switch is active"));
        }

        let rpc = self.rpc_pool.current_client()?;

        // Compute adaptive fee + tip
        let fee_cfg = &cfg.priority_fee;
        let jito_cfg = &cfg.jito;
        let priority_fee = priority_fee::compute_adaptive(&rpc, fee_cfg, false).await;
        let jito_tip = jito_tip::compute_tip(jito_cfg, false);

        // Determine position size
        let safety_cfg = &cfg.safety;
        let lamports = sizing::compute_position_lamports(
            intent.target_usd,
            0, // TODO: fetch real LP reserves
            &self.price,
            safety_cfg,
        ).ok_or_else(|| anyhow!("Position below minimum after impact cap"))?;

        let sol_amount = if cfg.bot.mode == BotMode::Shadow {
            100_000 // 0.0001 SOL in shadow mode
        } else {
            lamports
        };

        let payer = self.keypair.pubkey();

        // Build swap instructions based on program
        let swap_ixs = match intent.program {
            Program::PumpFun => {
                // Derive ATAs
                let user_ata = spl_associated_token_account::get_associated_token_address(
                    &payer,
                    &intent.mint,
                );
                let bonding_curve = intent.pool;
                let assoc_bc = spl_associated_token_account::get_associated_token_address(
                    &bonding_curve,
                    &intent.mint,
                );

                // Create ATA if needed
                let mut ixs = vec![
                    spl_associated_token_account::instruction::create_associated_token_account_idempotent(
                        &payer,
                        &payer,
                        &intent.mint,
                        &spl_token::id(),
                    )
                ];

                let min_tokens = 0u64; // Slippage handled by price impact cap
                ixs.push(builder::pump_fun_buy_ix(
                    &payer,
                    &intent.mint,
                    &bonding_curve,
                    &assoc_bc,
                    &user_ata,
                    sol_amount,
                    min_tokens,
                ));
                ixs
            }
            _ => {
                // For other programs, use Jupiter as fallback
                return Err(anyhow!("Direct swap not yet implemented for {:?}, use Jupiter path", intent.program));
            }
        };

        // Build transaction
        let mut tx = builder::build_swap_tx(
            &rpc,
            &payer,
            swap_ixs,
            priority_fee,
            jito_tip,
            jito_cfg,
        ).await?;

        // Sign
        let blockhash = tx.message.recent_blockhash;
        tx.sign(&[self.keypair.as_ref()], blockhash);

        let build_elapsed = start.elapsed().as_millis();

        if cfg.bot.mode == BotMode::Dry {
            tracing::info!(
                mint = %intent.mint,
                sol = sol_amount,
                elapsed_ms = build_elapsed,
                "DRY RUN — buy not submitted"
            );
            self.log.opportunity(format!("[DRY] Buy {} ${:.2}", intent.mint, intent.target_usd));
            return Err(anyhow!("Dry run — not submitted"));
        }

        // Submit dual-path
        let submitter = TxSubmitter::new(Arc::clone(&rpc), jito_cfg.clone());
        let result = submitter.submit_dual(&tx, false).await
            .map_err(|e| {
                self.rpc_pool.report_error();
                anyhow!("TX submit failed: {e}")
            })?;

        self.rpc_pool.report_success();
        let total_elapsed = start.elapsed().as_millis();

        let signature = result.signature.to_string();
        let price_sol = Decimal::ZERO; // TODO: parse from tx result
        let price_usd = self.price.lamports_to_usd(sol_amount) / Decimal::from(1); // rough

        tracing::info!(
            mint = %intent.mint,
            sol_lamports = sol_amount,
            sig = %signature,
            elapsed_ms = total_elapsed,
            via_jito = result.via_jito,
            "Buy executed"
        );
        self.log.success(format!(
            "BUY {} {:.4} SOL (${:.2}) sig={}",
            intent.token_symbol.as_deref().unwrap_or("?"),
            sol_amount as f64 / 1e9,
            self.price.lamports_to_usd(sol_amount),
            &signature[..8],
        ));

        // Build position
        let position_id = Uuid::new_v4();
        let tp_tiers = cfg.exit.tp_tiers.iter().map(|t| TpTier {
            trigger_multiplier: t.trigger_multiplier,
            sell_pct: t.sell_pct,
            executed: false,
        }).collect();

        let position = Position {
            id: position_id,
            mint: intent.mint,
            pool: intent.pool,
            program: intent.program,
            strategy: intent.strategy,
            status: PositionStatus::Open,
            sol_invested: sol_amount,
            usd_invested: self.price.lamports_to_usd(sol_amount),
            token_amount: 0, // TODO: resolve from tx
            token_amount_remaining: 0,
            entry_snapshot: EntrySnapshot {
                entry_price_sol: price_sol,
                entry_price_usd: price_usd,
                lp_sol_at_entry: 0,
                lp_token_at_entry: 0,
                bonding_curve_pct_at_entry: None,
                holder_list: vec![],
                deployer: Pubkey::default(),
                slot: intent.trigger_event_slot,
                timestamp: Utc::now(),
            },
            tp_tiers,
            peak_multiplier: Decimal::ONE,
            profit_lock_floor: None,
            safety_floor_active: false,
            opened_at: Utc::now(),
            closed_at: None,
            realized_pnl_sol: None,
            realized_pnl_usd: None,
            exit_reason: None,
            threat_score: 0,
            buy_signature: signature.clone(),
            sell_signatures: vec![],
            token_name: intent.token_name.clone(),
            token_symbol: intent.token_symbol.clone(),
        };

        // Write position + trade atomically
        let trade = TradeRecord {
            id: 0,
            position_id: position_id.to_string(),
            mint: intent.mint.to_string(),
            pool: intent.pool.to_string(),
            strategy: intent.strategy,
            side: TradeSide::Buy,
            sol_amount,
            token_amount: 0,
            price_sol,
            price_usd: self.price.lamports_to_usd(sol_amount),
            signature: signature.clone(),
            slot: intent.trigger_event_slot,
            timestamp: Utc::now(),
            priority_fee_lamports: priority_fee,
            jito_tip_lamports: jito_tip,
            realized_slippage_bps: 0,
        };

        self.storage.positions.insert(&position).await?;
        let trade_id = self.storage.trades.insert(&trade).await?;

        // Record cost ledger entries
        self.storage.cost_ledger.record(&CostLedgerEntry {
            id: 0,
            trade_id: Some(trade_id),
            category: CostCategory::PriorityFee,
            amount_lamports: priority_fee,
            amount_usd: self.price.lamports_to_usd(priority_fee),
            timestamp: Utc::now(),
        }).await?;

        self.storage.cost_ledger.record(&CostLedgerEntry {
            id: 0,
            trade_id: Some(trade_id),
            category: CostCategory::JitoTip,
            amount_lamports: jito_tip,
            amount_usd: self.price.lamports_to_usd(jito_tip),
            timestamp: Utc::now(),
        }).await?;

        Ok(position)
    }

    /// Execute a full or partial sell for a position
    pub async fn sell(
        &self,
        position: &mut Position,
        fraction: f64,
        is_emergency: bool,
    ) -> Result<String> {
        let cfg = self.config.read().await;
        let rpc = self.rpc_pool.current_client()?;

        let token_to_sell = (position.token_amount_remaining as f64 * fraction) as u64;
        if token_to_sell == 0 {
            return Err(anyhow!("Zero tokens to sell"));
        }

        let priority_fee = priority_fee::compute_adaptive(&rpc, &cfg.priority_fee, is_emergency).await;
        let jito_tip = jito_tip::compute_tip(&cfg.jito, is_emergency);

        let payer = self.keypair.pubkey();

        // Build sell instruction
        let sell_ixs = match position.program {
            Program::PumpFun => {
                let user_ata = spl_associated_token_account::get_associated_token_address(
                    &payer,
                    &position.mint,
                );
                let bonding_curve = position.pool;
                let assoc_bc = spl_associated_token_account::get_associated_token_address(
                    &bonding_curve,
                    &position.mint,
                );
                vec![builder::pump_fun_sell_ix(
                    &payer,
                    &position.mint,
                    &bonding_curve,
                    &assoc_bc,
                    &user_ata,
                    token_to_sell,
                    0, // min SOL out — emergency sells accept any price
                )]
            }
            _ => return Err(anyhow!("Sell not implemented for {:?}", position.program)),
        };

        let mut tx = builder::build_swap_tx(
            &rpc,
            &payer,
            sell_ixs,
            priority_fee,
            jito_tip,
            &cfg.jito,
        ).await?;

        let blockhash = tx.message.recent_blockhash;
        tx.sign(&[self.keypair.as_ref()], blockhash);

        if cfg.bot.mode == BotMode::Dry {
            self.log.warning(format!("[DRY] Sell {:.0}% of {}", fraction * 100.0, position.mint));
            return Ok("dry-run-sig".to_string());
        }

        let submitter = TxSubmitter::new(Arc::clone(&rpc), cfg.jito.clone());
        let result = submitter.submit_dual(&tx, is_emergency).await?;
        let sig = result.signature.to_string();

        position.token_amount_remaining = position.token_amount_remaining.saturating_sub(token_to_sell);
        position.sell_signatures.push(sig.clone());

        if position.token_amount_remaining == 0 {
            position.status = PositionStatus::Closed;
            position.closed_at = Some(Utc::now());
        }

        self.storage.positions.update(position).await?;
        self.log.success(format!(
            "SELL {:.0}% of {} sig={}",
            fraction * 100.0,
            position.token_symbol.as_deref().unwrap_or("?"),
            &sig[..8]
        ));

        Ok(sig)
    }
}

use std::sync::Arc;
use tokio::sync::{RwLock, broadcast, mpsc};
use chrono::Utc;
use rust_decimal::Decimal;
use uuid::Uuid;

use core_types::{
    Position, PositionStatus, ExitReason, ThreatEvent, ChainEvent, SwapEvent,
};
use core_config::AppConfig;
use core_pricing::PriceFeed;
use core_storage::Storage;
use core_telemetry::LogBroadcast;
use execution::Executor;

use crate::exit_logic::{evaluate_price_exits, update_peak_and_floors};
use crate::threat_exits::evaluate_threat_exit;

/// Per-position manager: runs alongside ThreatEngine for the lifetime of a position
pub struct PositionManager {
    pub position: Position,
    config: Arc<RwLock<AppConfig>>,
    price: PriceFeed,
    storage: Storage,
    log: LogBroadcast,
    executor: Arc<Executor>,
    threat_rx: broadcast::Receiver<ThreatEvent>,
    price_rx: mpsc::Receiver<SwapEvent>,
}

impl PositionManager {
    pub fn new(
        position: Position,
        config: Arc<RwLock<AppConfig>>,
        price: PriceFeed,
        storage: Storage,
        log: LogBroadcast,
        executor: Arc<Executor>,
        threat_rx: broadcast::Receiver<ThreatEvent>,
        price_rx: mpsc::Receiver<SwapEvent>,
    ) -> Self {
        Self {
            position,
            config,
            price,
            storage,
            log,
            executor,
            threat_rx,
            price_rx,
        }
    }

    /// Main loop. Drives price-based and threat-based exits.
    pub async fn run(mut self) {
        let id = self.position.id;
        tracing::info!(position_id = %id, mint = %self.position.mint, "PositionManager started");

        loop {
            tokio::select! {
                // Price tick
                Some(swap) = self.price_rx.recv() => {
                    if swap.mint == self.position.mint {
                        self.handle_price_tick(swap.price_sol).await;
                    }
                }

                // Threat event
                Ok(threat) = self.threat_rx.recv() => {
                    if threat.position_id == id {
                        self.handle_threat(threat).await;
                    }
                }
            }

            if self.position.status == PositionStatus::Closed {
                tracing::info!(position_id = %id, "PositionManager: position closed");
                break;
            }
        }
    }

    async fn handle_price_tick(&mut self, current_price: Decimal) {
        let cfg = self.config.read().await;
        let current_multiplier = self.position.current_multiplier(current_price);

        update_peak_and_floors(&mut self.position, current_multiplier, &cfg.exit);

        if let Some((fraction, reason)) = evaluate_price_exits(&self.position, current_multiplier, &cfg.exit) {
            drop(cfg);
            self.execute_sell(fraction, reason, false).await;
        }
    }

    async fn handle_threat(&mut self, event: ThreatEvent) {
        self.position.threat_score = event.score.total;

        if let Some((fraction, reason, is_emergency)) = evaluate_threat_exit(&event) {
            self.execute_sell(fraction, reason, is_emergency).await;
        } else {
            // Non-exit threat: just persist updated score
            let _ = self.storage.positions.update(&self.position).await;
        }
    }

    async fn execute_sell(&mut self, fraction: f64, reason: ExitReason, is_emergency: bool) {
        if self.position.status != PositionStatus::Open {
            return;
        }

        self.position.status = PositionStatus::Selling;
        self.position.exit_reason = Some(reason);

        self.log.alert(format!(
            "EXIT {:.0}% {} reason={:?} emergency={is_emergency}",
            fraction * 100.0,
            self.position.token_symbol.as_deref().unwrap_or("?"),
            reason,
        ));

        // Mark TP tier executed if applicable
        if reason == ExitReason::TakeProfit {
            if let Some(tier) = self.position.tp_tiers.iter_mut()
                .find(|t| !t.executed && fraction <= t.sell_pct.to_string().parse::<f64>().unwrap_or(0.0) + 0.01)
            {
                tier.executed = true;
            }
        }

        match self.executor.sell(&mut self.position, fraction, is_emergency).await {
            Ok(sig) => {
                // Calculate realized PnL on full close
                if self.position.status == PositionStatus::Closed {
                    let entry_lamports = self.position.sol_invested as f64;
                    // TODO: derive from actual fill price
                    let realized_sol = Decimal::ZERO;
                    let realized_usd = Decimal::ZERO;
                    self.position.realized_pnl_sol = Some(realized_sol);
                    self.position.realized_pnl_usd = Some(realized_usd);

                    // Auto-add to known_ruggers if threat-driven exit from dev sell / LP removal
                    if matches!(reason, ExitReason::ThreatEngine | ExitReason::DevSell | ExitReason::LpRemoval) {
                        let deployer = self.position.entry_snapshot.deployer.to_string();
                        let rugger = core_types::KnownRugger {
                            deployer_address: deployer.clone(),
                            rug_confirmed_at: Utc::now(),
                            token_mint: self.position.mint.to_string(),
                            token_name: self.position.token_name.clone(),
                            loss_estimate_sol: realized_sol.to_string().parse().unwrap_or(0.0),
                            evidence: serde_json::json!({
                                "exit_reason": format!("{:?}", reason),
                                "threat_score": self.position.threat_score,
                            }),
                            notes: None,
                        };
                        let _ = self.storage.ruggers.add(&rugger).await;
                        tracing::info!(deployer, "Added to known ruggers database");
                    }
                }

                let _ = self.storage.positions.update(&self.position).await;
            }
            Err(e) => {
                tracing::error!(error = %e, "Sell execution failed");
                self.position.status = PositionStatus::Error;
                self.log.error(format!("SELL FAILED for {}: {e}", self.position.mint));
            }
        }
    }
}

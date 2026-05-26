use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use uuid::Uuid;
use solana_sdk::pubkey::Pubkey;

use core_types::{
    ChainEvent, SwapEvent, LiquidityChangeEvent, WalletSwapEvent,
    ThreatEvent, ThreatSignal, Position, config_types::ThreatEngineConfig,
};
use core_storage::Storage;

use super::signals::{
    dev_wallet, holder_behavior, liquidity_watch, tx_pattern,
    bonding_curve as bc_signal, activity_freeze, social_decay,
    SignalContext,
};
use super::scorer::score_signals;
use super::alert::ThreatAlertSender;
use super::ring_buffer::RingBuffer;

/// Per-position threat engine task
pub struct ThreatEngine {
    position: Position,
    config: Arc<RwLock<core_config::AppConfig>>,
    storage: Storage,
    alert_tx: ThreatAlertSender,
    event_rx: mpsc::Receiver<ChainEvent>,
    /// Rolling 500-tx buffer for this pool
    tx_buffer: RingBuffer<(DateTime<Utc>, SwapEvent)>,
    wallet_buffer: Vec<(DateTime<Utc>, WalletSwapEvent)>,
    last_pool_activity: DateTime<Utc>,
    bonding_curve_pct: Option<Decimal>,
    bc_fill_history: Vec<(DateTime<Utc>, Decimal)>,
    current_price: Decimal,
}

impl ThreatEngine {
    pub fn new(
        position: Position,
        config: Arc<RwLock<core_config::AppConfig>>,
        storage: Storage,
        alert_tx: ThreatAlertSender,
        event_rx: mpsc::Receiver<ChainEvent>,
    ) -> Self {
        let entry_price = position.entry_snapshot.entry_price_sol;
        Self {
            position,
            config,
            storage,
            alert_tx,
            event_rx,
            tx_buffer: RingBuffer::new(500),
            wallet_buffer: Vec::new(),
            last_pool_activity: Utc::now(),
            bonding_curve_pct: None,
            bc_fill_history: Vec::new(),
            current_price: entry_price,
        }
    }

    /// Main event loop for one position. Runs until the position is closed.
    pub async fn run(mut self) {
        let position_id = self.position.id;
        tracing::info!(position_id = %position_id, "ThreatEngine started");

        let mut freeze_check = tokio::time::interval(tokio::time::Duration::from_secs(5));

        loop {
            tokio::select! {
                Some(event) = self.event_rx.recv() => {
                    self.handle_event(event).await;
                }
                _ = freeze_check.tick() => {
                    self.check_activity_freeze().await;
                }
            }
        }
    }

    async fn handle_event(&mut self, event: ChainEvent) {
        match event {
            ChainEvent::Swap(swap) => {
                if swap.mint == self.position.mint {
                    self.last_pool_activity = Utc::now();
                    self.current_price = swap.price_sol;
                    if let Some(pct) = swap.bonding_curve_pct {
                        self.bc_fill_history.push((Utc::now(), pct));
                        if self.bc_fill_history.len() > 20 {
                            self.bc_fill_history.remove(0);
                        }
                        self.bonding_curve_pct = Some(pct);
                    }
                    let ts = swap.timestamp;
                    self.tx_buffer.push((ts, swap.clone()));
                    self.evaluate_signals().await;
                }
            }
            ChainEvent::WalletSwap(ws) => {
                self.wallet_buffer.push((Utc::now(), ws.clone()));
                if self.wallet_buffer.len() > 100 {
                    self.wallet_buffer.remove(0);
                }
                self.evaluate_signals().await;
            }
            ChainEvent::LiquidityChange(lc) => {
                if lc.mint == self.position.mint {
                    self.last_pool_activity = Utc::now();
                    self.evaluate_liquidity(&lc).await;
                }
            }
            _ => {}
        }
    }

    async fn evaluate_signals(&mut self) {
        let cfg = self.config.read().await;
        let threat_cfg = &cfg.threat_engine;
        let weights = &threat_cfg.signal_weights;

        let recent_swaps: Vec<_> = self.tx_buffer.iter_recent()
            .cloned()
            .collect();

        let top_holders = &self.position.entry_snapshot.holder_list;

        let ctx = SignalContext {
            position_id: self.position.id,
            mint: self.position.mint,
            entry_sol_price: self.position.entry_snapshot.entry_price_sol,
            entry_lp_sol: self.position.entry_snapshot.lp_sol_at_entry,
            entry_time: self.position.entry_snapshot.timestamp,
            deployer: self.position.entry_snapshot.deployer,
            top_holders,
            weights,
        };

        let mut all_signals: Vec<ThreatSignal> = Vec::new();

        // Signal 1: Dev wallet
        let wallet_events: Vec<WalletSwapEvent> = self.wallet_buffer.iter()
            .map(|(_, e)| e.clone())
            .collect();
        let dev_signals = dev_wallet::evaluate(&ctx, &wallet_events, weights.dev_wallet);
        all_signals.extend(dev_signals);

        // Signal 2: Top holder behavior
        let holder_signals = holder_behavior::evaluate(&ctx, &recent_swaps, weights.top_holder);
        all_signals.extend(holder_signals);

        // Signal 4: Transaction patterns
        let pattern_signals = tx_pattern::evaluate(&ctx, &recent_swaps, weights.tx_pattern);
        all_signals.extend(pattern_signals);

        // Signal 5: Bonding curve (if applicable)
        if let Some(bc_pct) = self.bonding_curve_pct {
            let last_buy = recent_swaps.iter().rev()
                .find(|(_, s)| s.is_buy)
                .map(|(ts, _)| *ts);
            let bc_signals = bc_signal::evaluate(
                &ctx, bc_pct, last_buy, &self.bc_fill_history
            );
            all_signals.extend(bc_signals);
        }

        // Signal 7: Social decay (optional)
        if threat_cfg.enable_social_signal {
            let age_secs = ctx.position_age_secs() as u64;
            let social = social_decay::evaluate(true, age_secs);
            all_signals.extend(social);
        }

        if all_signals.is_empty() { return; }

        let triggering = all_signals.last().cloned().unwrap();
        let score = score_signals(
            self.position.id,
            self.position.mint,
            all_signals,
            &threat_cfg.action_thresholds,
        );

        let threat_event = ThreatEvent {
            position_id: self.position.id,
            mint: self.position.mint,
            score,
            triggering_signal: triggering,
            price_at_trigger: Some(self.current_price),
        };

        self.alert_tx.send(threat_event);
    }

    async fn evaluate_liquidity(&mut self, lc: &LiquidityChangeEvent) {
        let signals = liquidity_watch::evaluate(
            &SignalContext {
                position_id: self.position.id,
                mint: self.position.mint,
                entry_sol_price: self.position.entry_snapshot.entry_price_sol,
                entry_lp_sol: self.position.entry_snapshot.lp_sol_at_entry,
                entry_time: self.position.entry_snapshot.timestamp,
                deployer: self.position.entry_snapshot.deployer,
                top_holders: &self.position.entry_snapshot.holder_list,
                weights: &core_types::config_types::SignalWeights::default(),
            },
            lc,
        );

        if signals.is_empty() { return; }

        let cfg = self.config.read().await;
        let triggering = signals.last().cloned().unwrap();
        let score = score_signals(
            self.position.id,
            self.position.mint,
            signals,
            &cfg.threat_engine.action_thresholds,
        );

        self.alert_tx.send(ThreatEvent {
            position_id: self.position.id,
            mint: self.position.mint,
            score,
            triggering_signal: triggering,
            price_at_trigger: Some(self.current_price),
        });
    }

    async fn check_activity_freeze(&mut self) {
        let cfg = self.config.read().await;
        let freeze_thresholds = &cfg.threat_engine.activity_freeze_seconds_by_age;

        let current_pnl = self.position.pnl_pct(self.current_price);

        let signals = activity_freeze::evaluate(
            &SignalContext {
                position_id: self.position.id,
                mint: self.position.mint,
                entry_sol_price: self.position.entry_snapshot.entry_price_sol,
                entry_lp_sol: self.position.entry_snapshot.lp_sol_at_entry,
                entry_time: self.position.entry_snapshot.timestamp,
                deployer: self.position.entry_snapshot.deployer,
                top_holders: &self.position.entry_snapshot.holder_list,
                weights: &cfg.threat_engine.signal_weights,
            },
            self.last_pool_activity,
            current_pnl,
            freeze_thresholds,
        );

        if signals.is_empty() { return; }

        let triggering = signals.last().cloned().unwrap();
        let score = score_signals(
            self.position.id,
            self.position.mint,
            signals,
            &cfg.threat_engine.action_thresholds,
        );

        self.alert_tx.send(ThreatEvent {
            position_id: self.position.id,
            mint: self.position.mint,
            score,
            triggering_signal: triggering,
            price_at_trigger: Some(self.current_price),
        });
    }
}

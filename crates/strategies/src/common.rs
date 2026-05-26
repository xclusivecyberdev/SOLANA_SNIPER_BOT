use std::sync::Arc;
use tokio::sync::{RwLock, broadcast, mpsc};

use core_types::{BuyIntent, Position, ChainEvent, ThreatEvent, SwapEvent};
use core_config::AppConfig;
use core_pricing::PriceFeed;
use core_storage::Storage;
use core_telemetry::LogBroadcast;
use safety::{SafetyChecker, PoolInfo};
use execution::Executor;
use threat_engine::{ThreatEngine, ThreatAlertSender};
use position_manager::PositionManager;

/// Shared context passed to all strategies
#[derive(Clone)]
pub struct StrategyContext {
    pub config: Arc<RwLock<AppConfig>>,
    pub price: PriceFeed,
    pub storage: Storage,
    pub log: LogBroadcast,
    pub executor: Arc<Executor>,
    pub safety: Arc<SafetyChecker>,
    pub threat_alert_tx: ThreatAlertSender,
    pub position_event_tx: mpsc::Sender<(uuid::Uuid, ChainEvent)>,
}

/// After a successful buy, spawn the ThreatEngine and PositionManager for the position.
pub fn spawn_position(
    ctx: &StrategyContext,
    position: Position,
    threat_event_rx: mpsc::Receiver<ChainEvent>,
    price_rx: mpsc::Receiver<SwapEvent>,
) {
    let position_id = position.id;

    // Spawn ThreatEngine
    let threat_engine = ThreatEngine::new(
        position.clone(),
        Arc::clone(&ctx.config),
        ctx.storage.clone(),
        ctx.threat_alert_tx.clone(),
        threat_event_rx,
    );
    tokio::spawn(async move {
        threat_engine.run().await;
    });

    // Spawn PositionManager
    let threat_rx = ctx.threat_alert_tx.subscribe();
    let pm = PositionManager::new(
        position,
        Arc::clone(&ctx.config),
        ctx.price.clone(),
        ctx.storage.clone(),
        ctx.log.clone(),
        Arc::clone(&ctx.executor),
        threat_rx,
        price_rx,
    );
    tokio::spawn(async move {
        pm.run().await;
    });

    tracing::info!(position_id = %position_id, "Position tasks spawned (ThreatEngine + PositionManager)");
}

/// Try to execute a buy for a BuyIntent, running safety checks first.
/// Returns the new Position on success.
pub async fn try_buy(
    ctx: &StrategyContext,
    intent: BuyIntent,
    pool_info: &PoolInfo,
) -> anyhow::Result<Position> {
    // Safety checks
    let result = ctx.safety.check(&intent, pool_info).await;

    // Non-bypassable failures always block
    let non_bypassable_failed = result.failures.iter().any(|f| !f.is_bypassable);
    if non_bypassable_failed {
        let reasons: Vec<_> = result.failures.iter()
            .filter(|f| !f.is_bypassable)
            .map(|f| format!("#{}: {}", f.check_number, f.description))
            .collect();
        let msg = reasons.join("; ");
        ctx.log.warning(format!("Safety FAIL (non-bypassable) {}: {}", intent.mint, msg));
        tracing::warn!(mint = %intent.mint, failures = %msg, "Pre-buy safety blocked");
        return Err(anyhow::anyhow!("Non-bypassable safety check failed: {msg}"));
    }

    // Bypassable failures block unless bypass flag set
    if !intent.bypass_discretionary && !result.failures.is_empty() {
        let reasons: Vec<_> = result.failures.iter()
            .map(|f| format!("#{}: {}", f.check_number, f.description))
            .collect();
        let msg = reasons.join("; ");
        ctx.log.warning(format!("Safety FAIL {}: {}", intent.mint, msg));
        return Err(anyhow::anyhow!("Discretionary safety check failed: {msg}"));
    }

    // Route metadata failures to review queue
    for item in &result.review_queue {
        ctx.log.warning(format!("Review queue: {item}"));
    }

    // Execute buy
    ctx.executor.buy(&intent).await
}

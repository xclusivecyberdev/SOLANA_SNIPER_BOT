use std::sync::Arc;
use parking_lot::RwLock;
use chrono::{DateTime, Utc};
use tokio::sync::mpsc;
use anyhow::Result;

/// Monitors Yellowstone gRPC for event staleness and triggers reconnect
pub struct GrpcHeartbeat {
    last_event: Arc<RwLock<DateTime<Utc>>>,
    staleness_threshold_secs: u64,
    heartbeat_interval_secs: u64,
}

impl GrpcHeartbeat {
    pub fn new(staleness_threshold_secs: u64, heartbeat_interval_secs: u64) -> Self {
        Self {
            last_event: Arc::new(RwLock::new(Utc::now())),
            staleness_threshold_secs,
            heartbeat_interval_secs,
        }
    }

    pub fn beat(&self) {
        *self.last_event.write() = Utc::now();
    }

    pub fn is_stale(&self) -> bool {
        let age = Utc::now() - *self.last_event.read();
        age.num_seconds() as u64 > self.staleness_threshold_secs
    }

    pub fn last_event_secs_ago(&self) -> i64 {
        (Utc::now() - *self.last_event.read()).num_seconds()
    }

    /// Spawns a task that sends on `reconnect_tx` whenever staleness is detected
    pub fn spawn(self: Arc<Self>, reconnect_tx: mpsc::Sender<String>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(
                tokio::time::Duration::from_secs(self.heartbeat_interval_secs)
            );
            loop {
                interval.tick().await;
                if self.is_stale() {
                    let secs = self.last_event_secs_ago();
                    tracing::warn!(
                        seconds_stale = secs,
                        "gRPC connection stale, requesting reconnect"
                    );
                    let _ = reconnect_tx.send(format!("stale:{secs}s")).await;
                }
            }
        })
    }
}

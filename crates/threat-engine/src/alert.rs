use std::sync::Arc;
use tokio::sync::broadcast;
use core_types::ThreatEvent;

/// Sends ThreatEvents to PositionManager and UI WebSocket
#[derive(Clone)]
pub struct ThreatAlertSender {
    sender: Arc<broadcast::Sender<ThreatEvent>>,
}

impl ThreatAlertSender {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { sender: Arc::new(tx) }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ThreatEvent> {
        self.sender.subscribe()
    }

    pub fn send(&self, event: ThreatEvent) {
        if event.score.total > 0 {
            tracing::warn!(
                position_id = %event.position_id,
                mint = %event.mint,
                score = event.score.total,
                action = ?event.score.recommended_action,
                signal = %event.triggering_signal.description,
                "ThreatEvent emitted"
            );
        }
        let _ = self.sender.send(event);
    }
}

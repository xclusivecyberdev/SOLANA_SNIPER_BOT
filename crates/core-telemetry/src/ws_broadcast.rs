use std::sync::Arc;
use tokio::sync::broadcast;
use super::log_event::LogEvent;

/// Broadcast channel for real-time log events to WebSocket clients
#[derive(Clone)]
pub struct LogBroadcast {
    sender: Arc<broadcast::Sender<String>>,
}

impl LogBroadcast {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { sender: Arc::new(tx) }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.sender.subscribe()
    }

    pub fn send(&self, event: &LogEvent) {
        if let Ok(json) = serde_json::to_string(event) {
            // Drop send errors — no subscribers is fine
            let _ = self.sender.send(json);
        }
    }

    pub fn routine(&self, msg: impl Into<String>) {
        self.send(&LogEvent::routine(msg));
    }

    pub fn opportunity(&self, msg: impl Into<String>) {
        self.send(&LogEvent::opportunity(msg));
    }

    pub fn warning(&self, msg: impl Into<String>) {
        self.send(&LogEvent::warning(msg));
    }

    pub fn alert(&self, msg: impl Into<String>) {
        self.send(&LogEvent::alert(msg));
    }

    pub fn success(&self, msg: impl Into<String>) {
        self.send(&LogEvent::success(msg));
    }

    pub fn error(&self, msg: impl Into<String>) {
        self.send(&LogEvent::error(msg));
    }
}

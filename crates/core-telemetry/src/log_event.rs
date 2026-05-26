use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Routine,    // white
    Opportunity, // blue
    Warning,    // yellow
    Alert,      // orange
    Success,    // green
    Error,      // red
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEvent {
    pub level: LogLevel,
    pub message: String,
    pub context: Option<serde_json::Value>,
    pub timestamp: DateTime<Utc>,
}

impl LogEvent {
    pub fn routine(msg: impl Into<String>) -> Self {
        Self { level: LogLevel::Routine, message: msg.into(), context: None, timestamp: Utc::now() }
    }
    pub fn opportunity(msg: impl Into<String>) -> Self {
        Self { level: LogLevel::Opportunity, message: msg.into(), context: None, timestamp: Utc::now() }
    }
    pub fn warning(msg: impl Into<String>) -> Self {
        Self { level: LogLevel::Warning, message: msg.into(), context: None, timestamp: Utc::now() }
    }
    pub fn alert(msg: impl Into<String>) -> Self {
        Self { level: LogLevel::Alert, message: msg.into(), context: None, timestamp: Utc::now() }
    }
    pub fn success(msg: impl Into<String>) -> Self {
        Self { level: LogLevel::Success, message: msg.into(), context: None, timestamp: Utc::now() }
    }
    pub fn error(msg: impl Into<String>) -> Self {
        Self { level: LogLevel::Error, message: msg.into(), context: None, timestamp: Utc::now() }
    }

    pub fn with_context(mut self, ctx: serde_json::Value) -> Self {
        self.context = Some(ctx);
        self
    }
}

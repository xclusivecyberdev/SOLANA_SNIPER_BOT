use thiserror::Error;

#[derive(Error, Debug)]
pub enum BotError {
    #[error("Safety check failed: {0}")]
    SafetyCheckFailed(String),

    #[error("Non-bypassable safety check failed: {0}")]
    NonBypassableSafetyFailed(String),

    #[error("Execution error: {0}")]
    ExecutionError(String),

    #[error("RPC error: {0}")]
    RpcError(String),

    #[error("Wallet error: {0}")]
    WalletError(String),

    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Threat engine error: {0}")]
    ThreatEngineError(String),

    #[error("Position not found: {0}")]
    PositionNotFound(String),

    #[error("Kill switch active")]
    KillSwitchActive,

    #[error("Daily loss limit exceeded")]
    DailyLossLimitExceeded,

    #[error("Max concurrent positions reached for strategy {0}")]
    MaxConcurrentPositions(String),

    #[error("Anyhow: {0}")]
    Anyhow(#[from] anyhow::Error),
}

pub type BotResult<T> = Result<T, BotError>;

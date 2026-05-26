use std::path::PathBuf;
use std::time::Duration;
use anyhow::Result;
use tokio::time::sleep;

/// Heartbeat watchdog — runs as a separate async task (or separate process).
/// Checks that the main bot is writing heartbeat timestamps.
/// If stale, restarts the main process.
pub struct Watchdog {
    heartbeat_path: PathBuf,
    check_interval_secs: u64,
    stale_threshold_secs: u64,
}

impl Watchdog {
    pub fn new(heartbeat_path: &str, check_interval_secs: u64, stale_threshold_secs: u64) -> Self {
        Self {
            heartbeat_path: PathBuf::from(heartbeat_path),
            check_interval_secs,
            stale_threshold_secs,
        }
    }

    pub async fn run(&self) {
        let mut interval = tokio::time::interval(Duration::from_secs(self.check_interval_secs));
        loop {
            interval.tick().await;
            match self.check_heartbeat().await {
                Ok(age_secs) => {
                    if age_secs > self.stale_threshold_secs as i64 {
                        tracing::error!(
                            age_secs,
                            "Heartbeat stale — process wedged. Triggering restart."
                        );
                        // In a full deployment this would SIGTERM the main process.
                        // In the single-binary setup, we log and a systemd unit restarts it.
                        std::process::exit(1);
                    }
                }
                Err(e) => {
                    tracing::warn!("Watchdog: heartbeat check failed: {e}");
                }
            }
        }
    }

    async fn check_heartbeat(&self) -> Result<i64> {
        let content = tokio::fs::read_to_string(&self.heartbeat_path).await?;
        let ts: i64 = content.trim().parse()?;
        let age = chrono::Utc::now().timestamp() - ts;
        Ok(age)
    }
}

/// Task that writes the heartbeat file every N seconds
pub struct HeartbeatWriter {
    path: PathBuf,
    interval_secs: u64,
}

impl HeartbeatWriter {
    pub fn new(path: &str, interval_secs: u64) -> Self {
        Self { path: PathBuf::from(path), interval_secs }
    }

    pub async fn run(&self) {
        let mut interval = tokio::time::interval(Duration::from_secs(self.interval_secs));
        loop {
            interval.tick().await;
            let ts = chrono::Utc::now().timestamp().to_string();
            if let Err(e) = tokio::fs::write(&self.path, &ts).await {
                tracing::error!("Failed to write heartbeat: {e}");
            }
        }
    }
}

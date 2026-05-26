use anyhow::Result;
use std::sync::Arc;
use super::db::Database;

#[derive(Clone)]
pub struct StateStore {
    db: Arc<Database>,
}

impl StateStore {
    pub fn new(db: Arc<Database>) -> Self { Self { db } }

    pub async fn get(&self, key: &str) -> Result<Option<String>> {
        let row = sqlx::query!("SELECT value FROM bot_state WHERE key = ?1", key)
            .fetch_optional(&self.db.pool)
            .await?;
        Ok(row.map(|r| r.value))
    }

    pub async fn set(&self, key: &str, value: &str) -> Result<()> {
        let now = chrono::Utc::now().timestamp();
        sqlx::query!(
            "INSERT OR REPLACE INTO bot_state (key, value, updated_at) VALUES (?1, ?2, ?3)",
            key, value, now
        )
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    pub async fn is_kill_switch_active(&self) -> Result<bool> {
        let val = self.get("kill_switch").await?.unwrap_or_default();
        Ok(val == "true")
    }

    pub async fn set_kill_switch(&self, active: bool) -> Result<()> {
        self.set("kill_switch", if active { "true" } else { "false" }).await
    }

    pub async fn write_heartbeat(&self) -> Result<()> {
        let now = chrono::Utc::now().timestamp().to_string();
        self.set("heartbeat", &now).await
    }

    pub async fn last_heartbeat_secs_ago(&self) -> Result<i64> {
        let val = self.get("heartbeat").await?.unwrap_or_default();
        let ts: i64 = val.parse().unwrap_or(0);
        Ok(chrono::Utc::now().timestamp() - ts)
    }
}

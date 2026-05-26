use anyhow::Result;
use std::sync::Arc;
use chrono::Utc;
use core_types::{CostLedgerEntry, CostCategory};
use super::db::Database;

#[derive(Clone)]
pub struct CostLedgerStore {
    db: Arc<Database>,
}

impl CostLedgerStore {
    pub fn new(db: Arc<Database>) -> Self { Self { db } }

    pub async fn record(&self, entry: &CostLedgerEntry) -> Result<()> {
        let category = entry.category.label();
        let amount_usd = entry.amount_usd.to_string();
        let timestamp = entry.timestamp.timestamp();

        sqlx::query!(
            r#"
            INSERT INTO cost_ledger (trade_id, category, amount_lamports, amount_usd, timestamp)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            entry.trade_id, category,
            entry.amount_lamports as i64, amount_usd, timestamp
        )
        .execute(&self.db.pool)
        .await?;

        Ok(())
    }

    pub async fn summary_by_window(&self, since_timestamp: i64) -> Result<serde_json::Value> {
        let rows = sqlx::query!(
            r#"
            SELECT category, SUM(amount_lamports) as total_lamports
            FROM cost_ledger
            WHERE timestamp >= ?1
            GROUP BY category
            "#,
            since_timestamp
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut summary = serde_json::Map::new();
        for row in rows {
            summary.insert(row.category, serde_json::json!(row.total_lamports));
        }
        Ok(serde_json::Value::Object(summary))
    }

    pub async fn lifetime_summary(&self) -> Result<serde_json::Value> {
        self.summary_by_window(0).await
    }
}

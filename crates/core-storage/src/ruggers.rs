use anyhow::Result;
use std::sync::Arc;
use chrono::Utc;
use core_types::KnownRugger;
use super::db::Database;

#[derive(Clone)]
pub struct RuggerStore {
    db: Arc<Database>,
    /// In-memory set for O(1) hot-path lookup
    cache: std::sync::Arc<dashmap::DashSet<String>>,
}

impl RuggerStore {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db, cache: std::sync::Arc::new(dashmap::DashSet::new()) }
    }

    /// Load all known ruggers into cache — call once at startup
    pub async fn warm_cache(&self) -> Result<usize> {
        let rows = sqlx::query!("SELECT deployer_address FROM known_ruggers")
            .fetch_all(&self.db.pool)
            .await?;
        let count = rows.len();
        for row in rows {
            self.cache.insert(row.deployer_address);
        }
        tracing::info!("Rug cache warmed with {} known deployers", count);
        Ok(count)
    }

    /// O(1) check — used in hot buy path
    pub fn is_known_rugger(&self, deployer: &str) -> bool {
        self.cache.contains(deployer)
    }

    pub async fn add(&self, rugger: &KnownRugger) -> Result<()> {
        let confirmed_at = rugger.rug_confirmed_at.timestamp();
        let evidence = rugger.evidence.to_string();

        sqlx::query!(
            r#"
            INSERT OR REPLACE INTO known_ruggers
                (deployer_address, rug_confirmed_at, token_mint, token_name,
                 loss_estimate_sol, evidence, notes)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
            rugger.deployer_address,
            confirmed_at,
            rugger.token_mint,
            rugger.token_name,
            rugger.loss_estimate_sol,
            evidence,
            rugger.notes
        )
        .execute(&self.db.pool)
        .await?;

        self.cache.insert(rugger.deployer_address.clone());
        Ok(())
    }

    pub async fn remove(&self, deployer: &str) -> Result<()> {
        sqlx::query!("DELETE FROM known_ruggers WHERE deployer_address = ?1", deployer)
            .execute(&self.db.pool)
            .await?;
        self.cache.remove(deployer);
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<serde_json::Value>> {
        let rows = sqlx::query!(
            "SELECT * FROM known_ruggers ORDER BY rug_confirmed_at DESC"
        )
        .fetch_all(&self.db.pool)
        .await?;

        Ok(rows.into_iter().map(|r| serde_json::json!({
            "deployer": r.deployer_address,
            "token": r.token_name,
            "mint": r.token_mint,
            "loss_sol": r.loss_estimate_sol,
            "confirmed_at": r.rug_confirmed_at,
        })).collect())
    }

    /// Seed from a JSON array of known rugger records
    pub async fn seed_from_json(&self, json: &str) -> Result<usize> {
        let ruggers: Vec<KnownRugger> = serde_json::from_str(json)?;
        let count = ruggers.len();
        for r in &ruggers {
            self.add(r).await?;
        }
        tracing::info!("Seeded {} known ruggers from JSON", count);
        Ok(count)
    }
}

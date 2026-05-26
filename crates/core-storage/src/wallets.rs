use anyhow::Result;
use std::sync::Arc;
use core_types::WatchedWallet;
use super::db::Database;

#[derive(Clone)]
pub struct WalletStore {
    db: Arc<Database>,
}

impl WalletStore {
    pub fn new(db: Arc<Database>) -> Self { Self { db } }

    pub async fn add(&self, wallet: &WatchedWallet) -> Result<()> {
        let address = wallet.address.to_string();
        let position_size_usd = wallet.position_size_usd.map(|v| v.to_string());
        let added_at = wallet.added_at.timestamp();

        sqlx::query!(
            r#"
            INSERT OR REPLACE INTO watched_wallets
                (address, label, is_conviction, copy_sells, position_size_usd,
                 max_stale_ms, hit_count, win_count, added_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            address, wallet.label,
            wallet.is_conviction, wallet.copy_sells,
            position_size_usd,
            wallet.max_stale_ms as i64,
            wallet.hit_count, wallet.win_count,
            added_at
        )
        .execute(&self.db.pool)
        .await?;

        Ok(())
    }

    pub async fn remove(&self, address: &str) -> Result<()> {
        sqlx::query!("DELETE FROM watched_wallets WHERE address = ?1", address)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<serde_json::Value>> {
        let rows = sqlx::query!("SELECT * FROM watched_wallets ORDER BY added_at DESC")
            .fetch_all(&self.db.pool)
            .await?;

        Ok(rows.into_iter().map(|r| serde_json::json!({
            "address": r.address,
            "label": r.label,
            "is_conviction": r.is_conviction,
            "hit_count": r.hit_count,
            "win_count": r.win_count,
        })).collect())
    }

    pub async fn get_all_addresses(&self) -> Result<Vec<String>> {
        let rows = sqlx::query!("SELECT address FROM watched_wallets")
            .fetch_all(&self.db.pool)
            .await?;
        Ok(rows.into_iter().map(|r| r.address).collect())
    }

    pub async fn get_conviction_addresses(&self) -> Result<Vec<String>> {
        let rows = sqlx::query!(
            "SELECT address FROM watched_wallets WHERE is_conviction = 1"
        )
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.address).collect())
    }

    pub async fn increment_hit(&self, address: &str, win: bool) -> Result<()> {
        if win {
            sqlx::query!(
                "UPDATE watched_wallets SET hit_count = hit_count + 1, win_count = win_count + 1 WHERE address = ?1",
                address
            ).execute(&self.db.pool).await?;
        } else {
            sqlx::query!(
                "UPDATE watched_wallets SET hit_count = hit_count + 1 WHERE address = ?1",
                address
            ).execute(&self.db.pool).await?;
        }
        Ok(())
    }
}

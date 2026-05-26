use anyhow::Result;
use std::sync::Arc;
use core_types::{TradeRecord, TradeSide};
use super::db::Database;

#[derive(Clone)]
pub struct TradeStore {
    db: Arc<Database>,
}

impl TradeStore {
    pub fn new(db: Arc<Database>) -> Self { Self { db } }

    pub async fn insert(&self, trade: &TradeRecord) -> Result<i64> {
        let position_id = &trade.position_id;
        let mint = &trade.mint;
        let pool = &trade.pool;
        let strategy = serde_json::to_string(&trade.strategy)?;
        let side = match trade.side { TradeSide::Buy => "buy", TradeSide::Sell => "sell" };
        let price_sol = trade.price_sol.to_string();
        let price_usd = trade.price_usd.to_string();
        let timestamp = trade.timestamp.timestamp();

        let id = sqlx::query!(
            r#"
            INSERT INTO trades (
                position_id, mint, pool, strategy, side,
                sol_amount, token_amount, price_sol, price_usd,
                signature, slot, timestamp,
                priority_fee_lamports, jito_tip_lamports, realized_slippage_bps
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9,
                ?10, ?11, ?12,
                ?13, ?14, ?15
            )
            "#,
            position_id, mint, pool, strategy, side,
            trade.sol_amount as i64, trade.token_amount as i64,
            price_sol, price_usd,
            trade.signature, trade.slot as i64, timestamp,
            trade.priority_fee_lamports as i64,
            trade.jito_tip_lamports as i64,
            trade.realized_slippage_bps
        )
        .execute(&self.db.pool)
        .await?
        .last_insert_rowid();

        Ok(id)
    }

    pub async fn recent(&self, limit: i64) -> Result<Vec<serde_json::Value>> {
        let rows = sqlx::query!(
            r#"SELECT * FROM trades ORDER BY timestamp DESC LIMIT ?1"#,
            limit
        )
        .fetch_all(&self.db.pool)
        .await?;

        Ok(rows.into_iter().map(|r| serde_json::json!({
            "id": r.id,
            "position_id": r.position_id,
            "mint": r.mint,
            "side": r.side,
            "sol_amount": r.sol_amount,
            "signature": r.signature,
            "timestamp": r.timestamp,
        })).collect())
    }
}

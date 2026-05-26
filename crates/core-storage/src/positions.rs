use anyhow::Result;
use std::sync::Arc;
use chrono::Utc;
use uuid::Uuid;
use core_types::{Position, PositionStatus};
use super::db::Database;

#[derive(Clone)]
pub struct PositionStore {
    db: Arc<Database>,
}

impl PositionStore {
    pub fn new(db: Arc<Database>) -> Self { Self { db } }

    pub async fn insert(&self, pos: &Position) -> Result<()> {
        let id = pos.id.to_string();
        let mint = pos.mint.to_string();
        let pool = pos.pool.to_string();
        let program = serde_json::to_string(&pos.program)?;
        let strategy = serde_json::to_string(&pos.strategy)?;
        let status = serde_json::to_string(&pos.status)?;
        let entry_snapshot = serde_json::to_string(&pos.entry_snapshot)?;
        let tp_tiers = serde_json::to_string(&pos.tp_tiers)?;
        let peak_multiplier = pos.peak_multiplier.to_string();
        let profit_lock_floor = pos.profit_lock_floor.map(|f| f.to_string());
        let usd_invested = pos.usd_invested.to_string();
        let sell_sigs = serde_json::to_string(&pos.sell_signatures)?;
        let opened_at = pos.opened_at.timestamp();
        let closed_at = pos.closed_at.map(|t| t.timestamp());
        let realized_pnl_sol = pos.realized_pnl_sol.map(|v| v.to_string());
        let realized_pnl_usd = pos.realized_pnl_usd.map(|v| v.to_string());
        let exit_reason = pos.exit_reason.as_ref().map(|r| serde_json::to_string(r).unwrap());

        sqlx::query!(
            r#"
            INSERT INTO positions (
                id, mint, pool, program, strategy, status,
                sol_invested, usd_invested, token_amount, token_amount_remaining,
                entry_snapshot, tp_tiers, peak_multiplier, profit_lock_floor,
                safety_floor_active, threat_score, buy_signature, sell_signatures,
                token_name, token_symbol, opened_at, closed_at,
                realized_pnl_sol, realized_pnl_usd, exit_reason
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, ?9, ?10,
                ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18,
                ?19, ?20, ?21, ?22,
                ?23, ?24, ?25
            )
            "#,
            id, mint, pool, program, strategy, status,
            pos.sol_invested as i64, usd_invested,
            pos.token_amount as i64, pos.token_amount_remaining as i64,
            entry_snapshot, tp_tiers, peak_multiplier, profit_lock_floor,
            pos.safety_floor_active, pos.threat_score,
            pos.buy_signature, sell_sigs,
            pos.token_name, pos.token_symbol,
            opened_at, closed_at,
            realized_pnl_sol, realized_pnl_usd, exit_reason
        )
        .execute(&self.db.pool)
        .await?;

        Ok(())
    }

    pub async fn update(&self, pos: &Position) -> Result<()> {
        let id = pos.id.to_string();
        let status = serde_json::to_string(&pos.status)?;
        let tp_tiers = serde_json::to_string(&pos.tp_tiers)?;
        let peak_multiplier = pos.peak_multiplier.to_string();
        let profit_lock_floor = pos.profit_lock_floor.map(|f| f.to_string());
        let sell_sigs = serde_json::to_string(&pos.sell_signatures)?;
        let closed_at = pos.closed_at.map(|t| t.timestamp());
        let realized_pnl_sol = pos.realized_pnl_sol.map(|v| v.to_string());
        let realized_pnl_usd = pos.realized_pnl_usd.map(|v| v.to_string());
        let exit_reason = pos.exit_reason.as_ref().map(|r| serde_json::to_string(r).unwrap());
        let now = Utc::now().timestamp();

        sqlx::query!(
            r#"
            UPDATE positions SET
                status = ?2, token_amount_remaining = ?3, tp_tiers = ?4,
                peak_multiplier = ?5, profit_lock_floor = ?6, safety_floor_active = ?7,
                threat_score = ?8, sell_signatures = ?9,
                closed_at = ?10, realized_pnl_sol = ?11, realized_pnl_usd = ?12,
                exit_reason = ?13, updated_at = ?14
            WHERE id = ?1
            "#,
            id, status,
            pos.token_amount_remaining as i64, tp_tiers,
            peak_multiplier, profit_lock_floor, pos.safety_floor_active,
            pos.threat_score, sell_sigs,
            closed_at, realized_pnl_sol, realized_pnl_usd,
            exit_reason, now
        )
        .execute(&self.db.pool)
        .await?;

        Ok(())
    }

    pub async fn get_open(&self) -> Result<Vec<serde_json::Value>> {
        let rows = sqlx::query!(
            "SELECT * FROM positions WHERE status IN ('Open', 'Selling') ORDER BY opened_at ASC"
        )
        .fetch_all(&self.db.pool)
        .await?;

        Ok(rows.into_iter().map(|r| serde_json::json!({
            "id": r.id,
            "mint": r.mint,
            "pool": r.pool,
            "status": r.status,
            "sol_invested": r.sol_invested,
            "token_name": r.token_name,
            "token_symbol": r.token_symbol,
            "threat_score": r.threat_score,
            "opened_at": r.opened_at,
        })).collect())
    }

    pub async fn get_by_id(&self, id: &Uuid) -> Result<Option<serde_json::Value>> {
        let id_str = id.to_string();
        let row = sqlx::query!(
            "SELECT * FROM positions WHERE id = ?1",
            id_str
        )
        .fetch_optional(&self.db.pool)
        .await?;

        Ok(row.map(|r| serde_json::json!({
            "id": r.id,
            "mint": r.mint,
            "pool": r.pool,
            "strategy": r.strategy,
            "status": r.status,
            "entry_snapshot": r.entry_snapshot,
            "tp_tiers": r.tp_tiers,
            "peak_multiplier": r.peak_multiplier,
            "threat_score": r.threat_score,
        })))
    }

    pub async fn count_open_by_strategy(&self, strategy: &str) -> Result<i64> {
        let count = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM positions WHERE strategy = ?1 AND status IN ('Open', 'Selling')",
            strategy
        )
        .fetch_one(&self.db.pool)
        .await?;
        Ok(count)
    }

    pub async fn get_laggard_for_stall_sell(&self, strategy: &str) -> Result<Option<String>> {
        // Returns the position ID of the longest-open position that hasn't hit TP tier 1
        let row = sqlx::query!(
            r#"
            SELECT id FROM positions
            WHERE strategy = ?1 AND status = 'Open'
            ORDER BY opened_at ASC
            LIMIT 1
            "#,
            strategy
        )
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row.map(|r| r.id))
    }
}

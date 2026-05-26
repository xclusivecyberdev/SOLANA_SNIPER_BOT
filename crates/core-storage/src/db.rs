use anyhow::{anyhow, Result};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use std::path::Path;

pub struct Database {
    pub pool: SqlitePool,
}

impl Database {
    pub async fn open(db_path: &str) -> Result<Self> {
        // Create parent directory if needed
        if let Some(parent) = Path::new(db_path).parent() {
            tokio::fs::create_dir_all(parent).await
                .map_err(|e| anyhow!("Cannot create data directory: {e}"))?;
        }

        let url = format!("sqlite://{}?mode=rwc", db_path);
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
            .map_err(|e| anyhow!("Cannot open SQLite at {db_path}: {e}"))?;

        // Run migrations inline (embed at compile time in production)
        sqlx::migrate!("../../migrations")
            .run(&pool)
            .await
            .map_err(|e| anyhow!("Migration failed: {e}"))?;

        // Enable WAL mode for concurrent reads
        sqlx::query("PRAGMA journal_mode=WAL").execute(&pool).await?;
        sqlx::query("PRAGMA synchronous=NORMAL").execute(&pool).await?;
        sqlx::query("PRAGMA foreign_keys=ON").execute(&pool).await?;

        tracing::info!("SQLite database opened at {db_path} (WAL mode)");
        Ok(Self { pool })
    }
}

mod db;
mod positions;
mod trades;
mod cost_ledger;
mod ruggers;
mod wallets;
mod state;

pub use db::Database;
pub use positions::PositionStore;
pub use trades::TradeStore;
pub use cost_ledger::CostLedgerStore;
pub use ruggers::RuggerStore;
pub use wallets::WalletStore;
pub use state::StateStore;

use std::sync::Arc;

/// Unified storage handle — cheap to clone, backed by a single connection pool
#[derive(Clone)]
pub struct Storage {
    pub db: Arc<Database>,
    pub positions: PositionStore,
    pub trades: TradeStore,
    pub cost_ledger: CostLedgerStore,
    pub ruggers: RuggerStore,
    pub wallets: WalletStore,
    pub state: StateStore,
}

impl Storage {
    pub async fn open(db_path: &str) -> anyhow::Result<Self> {
        let db = Arc::new(Database::open(db_path).await?);
        Ok(Self {
            positions: PositionStore::new(Arc::clone(&db)),
            trades: TradeStore::new(Arc::clone(&db)),
            cost_ledger: CostLedgerStore::new(Arc::clone(&db)),
            ruggers: RuggerStore::new(Arc::clone(&db)),
            wallets: WalletStore::new(Arc::clone(&db)),
            state: StateStore::new(Arc::clone(&db)),
            db,
        })
    }
}

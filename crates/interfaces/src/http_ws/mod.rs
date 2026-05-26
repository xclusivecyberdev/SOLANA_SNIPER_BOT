use std::sync::Arc;
use axum::{
    Router,
    routing::{get, post},
    extract::{State, ws::{WebSocket, WebSocketUpgrade, Message}},
    response::{Response, IntoResponse},
    Json,
};
use tower_http::cors::{CorsLayer, Any};
use tower_http::services::ServeDir;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use anyhow::Result;

use core_config::AppConfig;
use core_storage::Storage;
use core_pricing::PriceFeed;
use core_telemetry::LogBroadcast;
use threat_engine::ThreatAlertSender;
use core_types::BotMode;

mod routes;
pub use routes::*;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<AppConfig>>,
    pub storage: Storage,
    pub price: PriceFeed,
    pub log_broadcast: LogBroadcast,
    pub threat_tx: ThreatAlertSender,
    pub bot_wallet_pubkey: String,
}

pub struct HttpServer {
    state: AppState,
    bind_addr: String,
    web_dist_path: String,
}

impl HttpServer {
    pub fn new(
        state: AppState,
        bind_addr: impl Into<String>,
        web_dist_path: impl Into<String>,
    ) -> Self {
        Self {
            state,
            bind_addr: bind_addr.into(),
            web_dist_path: web_dist_path.into(),
        }
    }

    pub async fn run(self) -> Result<()> {
        let state = self.state;

        let app = Router::new()
            // API routes
            .route("/api/status", get(routes::get_status))
            .route("/api/positions", get(routes::get_positions))
            .route("/api/positions/:id/close", post(routes::close_position))
            .route("/api/trades", get(routes::get_trades))
            .route("/api/threats", get(routes::get_threats))
            .route("/api/config", get(routes::get_config).post(routes::update_config))
            .route("/api/kill-switch", post(routes::toggle_kill_switch))
            .route("/api/ruggers", get(routes::get_ruggers).post(routes::add_rugger))
            .route("/api/ruggers/:address", axum::routing::delete(routes::remove_rugger))
            .route("/api/wallets", get(routes::get_wallets).post(routes::add_wallet))
            .route("/api/wallets/:address", axum::routing::delete(routes::remove_wallet))
            .route("/api/cost-ledger", get(routes::get_cost_ledger))
            .route("/api/withdraw", post(routes::withdraw))
            .route("/api/hot-reload", post(routes::hot_reload_config))
            // WebSocket
            .route("/ws/log", get(routes::ws_log_handler))
            .route("/ws/threats", get(routes::ws_threats_handler))
            .route("/ws/positions", get(routes::ws_positions_handler))
            // Static web UI
            .nest_service("/", ServeDir::new(&self.web_dist_path).fallback(
                ServeDir::new(&self.web_dist_path)
            ))
            .layer(CorsLayer::permissive())
            .with_state(state);

        let listener = tokio::net::TcpListener::bind(&self.bind_addr).await?;
        tracing::info!(addr = %self.bind_addr, "HTTP server listening");
        axum::serve(listener, app).await?;
        Ok(())
    }
}

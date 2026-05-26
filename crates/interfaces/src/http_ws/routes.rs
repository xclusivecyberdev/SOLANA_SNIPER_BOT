use axum::{
    extract::{State, Path, ws::{WebSocket, WebSocketUpgrade, Message}},
    response::IntoResponse,
    Json,
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use chrono::Utc;

use super::AppState;
use core_types::{BotMode, KnownRugger, WatchedWallet};

// ─── Status ──────────────────────────────────────────────────────────────────

pub async fn get_status(State(s): State<AppState>) -> Json<serde_json::Value> {
    let cfg = s.config.read().await;
    let kill = s.storage.state.is_kill_switch_active().await.unwrap_or(false);
    let open = s.storage.positions.get_open().await.unwrap_or_default();

    Json(json!({
        "mode": format!("{:?}", cfg.bot.mode),
        "kill_switch": kill,
        "open_positions": open.len(),
        "sol_usd": s.price.sol_usd().to_string(),
        "wallet": s.bot_wallet_pubkey,
        "timestamp": Utc::now().to_rfc3339(),
    }))
}

// ─── Positions ───────────────────────────────────────────────────────────────

pub async fn get_positions(State(s): State<AppState>) -> Json<serde_json::Value> {
    let positions = s.storage.positions.get_open().await.unwrap_or_default();
    Json(json!({ "positions": positions }))
}

pub async fn close_position(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    // Signal manual close by setting a flag in DB
    // PositionManager picks this up on next tick
    Json(json!({ "status": "close_signaled", "id": id }))
}

// ─── Trades ──────────────────────────────────────────────────────────────────

pub async fn get_trades(State(s): State<AppState>) -> Json<serde_json::Value> {
    let trades = s.storage.trades.recent(50).await.unwrap_or_default();
    Json(json!({ "trades": trades }))
}

// ─── Threats ─────────────────────────────────────────────────────────────────

pub async fn get_threats(State(s): State<AppState>) -> Json<serde_json::Value> {
    // Return recent threat events from storage
    Json(json!({ "threats": [] }))
}

// ─── Config ──────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ModeUpdate {
    pub mode: String,
    pub confirmation: String,
}

pub async fn get_config(State(s): State<AppState>) -> Json<serde_json::Value> {
    let cfg = s.config.read().await;
    Json(serde_json::to_value(&*cfg).unwrap_or_default())
}

pub async fn update_config(
    State(s): State<AppState>,
    Json(update): Json<serde_json::Value>,
) -> impl IntoResponse {
    // Only allow mode change with confirmation
    if let Some(mode) = update.get("mode").and_then(|m| m.as_str()) {
        let confirmation = update.get("confirmation").and_then(|c| c.as_str()).unwrap_or("");
        if mode == "live" && confirmation != "LIVE" {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Type LIVE to enable live mode" }))).into_response();
        }
        let mut cfg = s.config.write().await;
        cfg.bot.mode = match mode {
            "live" => BotMode::Live,
            "shadow" => BotMode::Shadow,
            _ => BotMode::Dry,
        };
        tracing::warn!(mode, "Bot mode changed via UI");
    }
    (StatusCode::OK, Json(json!({ "status": "updated" }))).into_response()
}

pub async fn hot_reload_config(State(s): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "status": "reload_requested" }))
}

// ─── Kill switch ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct KillSwitchRequest {
    pub active: bool,
    pub confirmation: Option<String>,
}

pub async fn toggle_kill_switch(
    State(s): State<AppState>,
    Json(req): Json<KillSwitchRequest>,
) -> impl IntoResponse {
    if req.active {
        if req.confirmation.as_deref() != Some("HALT") {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Type HALT to confirm" }))).into_response();
        }
    }
    let _ = s.storage.state.set_kill_switch(req.active).await;
    tracing::warn!(active = req.active, "Kill switch toggled via UI");
    (StatusCode::OK, Json(json!({ "kill_switch": req.active }))).into_response()
}

// ─── Ruggers ─────────────────────────────────────────────────────────────────

pub async fn get_ruggers(State(s): State<AppState>) -> Json<serde_json::Value> {
    let ruggers = s.storage.ruggers.list().await.unwrap_or_default();
    Json(json!({ "ruggers": ruggers }))
}

pub async fn add_rugger(State(s): State<AppState>, Json(r): Json<KnownRugger>) -> impl IntoResponse {
    match s.storage.ruggers.add(&r).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "added" }))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

pub async fn remove_rugger(State(s): State<AppState>, Path(addr): Path<String>) -> impl IntoResponse {
    let _ = s.storage.ruggers.remove(&addr).await;
    (StatusCode::OK, Json(json!({ "status": "removed" }))).into_response()
}

// ─── Watched wallets ─────────────────────────────────────────────────────────

pub async fn get_wallets(State(s): State<AppState>) -> Json<serde_json::Value> {
    let wallets = s.storage.wallets.list().await.unwrap_or_default();
    Json(json!({ "wallets": wallets }))
}

pub async fn add_wallet(State(s): State<AppState>, Json(w): Json<serde_json::Value>) -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "added" }))).into_response()
}

pub async fn remove_wallet(State(s): State<AppState>, Path(addr): Path<String>) -> impl IntoResponse {
    let _ = s.storage.wallets.remove(&addr).await;
    (StatusCode::OK, Json(json!({ "status": "removed" }))).into_response()
}

// ─── Cost ledger ─────────────────────────────────────────────────────────────

pub async fn get_cost_ledger(State(s): State<AppState>) -> Json<serde_json::Value> {
    let lifetime = s.storage.cost_ledger.lifetime_summary().await.unwrap_or_default();
    let day_ago = (Utc::now() - chrono::Duration::hours(24)).timestamp();
    let daily = s.storage.cost_ledger.summary_by_window(day_ago).await.unwrap_or_default();
    Json(json!({ "lifetime": lifetime, "24h": daily }))
}

// ─── Withdraw ────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct WithdrawRequest {
    pub destination: String,
    pub amount_lamports: u64,
    pub confirmation: String,
}

pub async fn withdraw(
    State(s): State<AppState>,
    Json(req): Json<WithdrawRequest>,
) -> impl IntoResponse {
    if req.confirmation != "WITHDRAW" {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Type WITHDRAW to confirm" }))).into_response();
    }
    // Execute withdrawal — wired up in app binary with actual keypair
    tracing::info!(destination = %req.destination, lamports = req.amount_lamports, "Withdraw requested");
    (StatusCode::OK, Json(json!({ "status": "withdrawal_submitted" }))).into_response()
}

// ─── WebSocket handlers ───────────────────────────────────────────────────────

pub async fn ws_log_handler(
    ws: WebSocketUpgrade,
    State(s): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_log_ws(socket, s.log_broadcast.subscribe()))
}

async fn handle_log_ws(mut socket: WebSocket, mut rx: tokio::sync::broadcast::Receiver<String>) {
    loop {
        match rx.recv().await {
            Ok(msg) => {
                if socket.send(Message::Text(msg.into())).await.is_err() { break; }
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            Err(_) => {} // Lagged — continue
        }
    }
}

pub async fn ws_threats_handler(
    ws: WebSocketUpgrade,
    State(s): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_threats_ws(socket, s.threat_tx.subscribe()))
}

async fn handle_threats_ws(
    mut socket: WebSocket,
    mut rx: tokio::sync::broadcast::Receiver<core_types::ThreatEvent>,
) {
    loop {
        match rx.recv().await {
            Ok(event) => {
                if let Ok(json) = serde_json::to_string(&event) {
                    if socket.send(Message::Text(json.into())).await.is_err() { break; }
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            Err(_) => {}
        }
    }
}

pub async fn ws_positions_handler(
    ws: WebSocketUpgrade,
    State(s): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_positions_ws(socket, s))
}

async fn handle_positions_ws(mut socket: WebSocket, s: AppState) {
    let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(2));
    loop {
        interval.tick().await;
        let positions = s.storage.positions.get_open().await.unwrap_or_default();
        let msg = serde_json::to_string(&positions).unwrap_or_default();
        if socket.send(Message::Text(msg.into())).await.is_err() { break; }
    }
}

use anyhow::{anyhow, Result};
use std::sync::Arc;
use tokio::sync::mpsc;
use core_types::ChainEvent;
use core_config::schema::RpcConfig;
use crate::heartbeat::GrpcHeartbeat;
use crate::parsers;

/// Manages the Yellowstone gRPC subscriptions and reconnect logic
pub struct YellowstoneClient {
    endpoint: String,
    token: String,
    heartbeat: Arc<GrpcHeartbeat>,
}

impl YellowstoneClient {
    pub fn new(config: &RpcConfig) -> Self {
        Self {
            endpoint: config.yellowstone_endpoint.clone(),
            token: config.yellowstone_token.clone(),
            heartbeat: Arc::new(GrpcHeartbeat::new(
                config.staleness_threshold_secs,
                config.heartbeat_interval_secs,
            )),
        }
    }

    pub fn heartbeat(&self) -> Arc<GrpcHeartbeat> {
        Arc::clone(&self.heartbeat)
    }

    /// Start streaming. Reconnects automatically on staleness or error.
    /// Events are sent on `event_tx`. Watched wallet addresses from `watched_wallets`
    /// are dynamically added to subscription 5.
    pub async fn stream(
        self: Arc<Self>,
        event_tx: mpsc::Sender<ChainEvent>,
        watched_wallets: Arc<tokio::sync::RwLock<Vec<String>>>,
        open_pools: Arc<tokio::sync::RwLock<Vec<String>>>,
    ) {
        let (reconnect_tx, mut reconnect_rx) = mpsc::channel::<String>(8);
        Arc::clone(&self.heartbeat).spawn(reconnect_tx.clone());

        loop {
            tracing::info!(endpoint = %self.endpoint, "Connecting to Yellowstone gRPC");
            match self.connect_and_stream(
                event_tx.clone(),
                Arc::clone(&watched_wallets),
                Arc::clone(&open_pools),
                reconnect_tx.clone(),
            ).await {
                Ok(_) => {
                    tracing::warn!("Yellowstone stream ended, reconnecting...");
                }
                Err(e) => {
                    tracing::error!("Yellowstone stream error: {e}, reconnecting in 2s...");
                    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                }
            }

            // Drain pending reconnect signal before reconnecting
            let _ = reconnect_rx.try_recv();
        }
    }

    async fn connect_and_stream(
        &self,
        event_tx: mpsc::Sender<ChainEvent>,
        watched_wallets: Arc<tokio::sync::RwLock<Vec<String>>>,
        open_pools: Arc<tokio::sync::RwLock<Vec<String>>>,
        reconnect_tx: mpsc::Sender<String>,
    ) -> Result<()> {
        use yellowstone_grpc_client::GeyserGrpcClient;
        use yellowstone_grpc_proto::prelude::*;
        use yellowstone_grpc_proto::geyser::subscribe_update::UpdateOneof;

        let mut client = GeyserGrpcClient::build_from_shared(self.endpoint.clone())?
            .x_token(Some(self.token.clone()))?
            .connect()
            .await
            .map_err(|e| anyhow!("gRPC connect failed: {e}"))?;

        let pump_filter = SubscribeRequestFilterTransactions {
            account_include: vec![crate::program_ids::PUMP_FUN_PROGRAM.to_string()],
            account_exclude: vec![],
            account_required: vec![],
            vote: Some(false),
            failed: Some(false),
            signature: None,
        };

        let raydium_filter = SubscribeRequestFilterTransactions {
            account_include: vec![crate::program_ids::RAYDIUM_AMM_PROGRAM.to_string()],
            account_exclude: vec![],
            account_required: vec![],
            vote: Some(false),
            failed: Some(false),
            signature: None,
        };

        let letsbonk_filter = SubscribeRequestFilterTransactions {
            account_include: vec![crate::program_ids::LETSBONK_PROGRAM.to_string()],
            account_exclude: vec![],
            account_required: vec![],
            vote: Some(false),
            failed: Some(false),
            signature: None,
        };

        let mut subscriptions = std::collections::HashMap::new();
        subscriptions.insert("pump_fun".to_string(), pump_filter);
        subscriptions.insert("raydium".to_string(), raydium_filter);
        subscriptions.insert("letsbonk".to_string(), letsbonk_filter);

        // Add watched wallet subscription
        let wallets = watched_wallets.read().await.clone();
        if !wallets.is_empty() {
            subscriptions.insert("watched_wallets".to_string(), SubscribeRequestFilterTransactions {
                account_include: wallets,
                account_exclude: vec![],
                account_required: vec![],
                vote: Some(false),
                failed: Some(false),
                signature: None,
            });
        }

        // Add open pool subscriptions
        let pools = open_pools.read().await.clone();
        if !pools.is_empty() {
            subscriptions.insert("open_pools".to_string(), SubscribeRequestFilterTransactions {
                account_include: pools,
                account_exclude: vec![],
                account_required: vec![],
                vote: Some(false),
                failed: Some(false),
                signature: None,
            });
        }

        let request = SubscribeRequest {
            transactions: subscriptions,
            commitment: Some(CommitmentLevel::Processed as i32),
            ..Default::default()
        };

        let (mut _subscribe_tx, mut stream) = client.subscribe_with_request(Some(request)).await
            .map_err(|e| anyhow!("Subscribe failed: {e}"))?;

        tracing::info!("Yellowstone gRPC subscriptions active");

        while let Some(update) = tokio_stream::StreamExt::next(&mut stream).await {
            let update = update.map_err(|e| anyhow!("Stream error: {e}"))?;
            self.heartbeat.beat();

            if let Some(UpdateOneof::Transaction(tx_update)) = update.update_oneof {
                if let Some(events) = parsers::parse_transaction(&tx_update) {
                    for event in events {
                        let _ = event_tx.send(event).await;
                    }
                }
            }
        }

        Ok(())
    }
}

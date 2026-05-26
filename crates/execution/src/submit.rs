use anyhow::{anyhow, Result};
use solana_sdk::{
    transaction::Transaction,
    signature::Signature,
    commitment_config::CommitmentConfig,
};
use solana_client::nonblocking::rpc_client::RpcClient;
use std::sync::Arc;
use core_config::schema::JitoConfig;

#[derive(Debug, Clone)]
pub struct SubmitResult {
    pub signature: Signature,
    pub confirmed: bool,
    pub via_jito: bool,
    pub slot: Option<u64>,
}

pub struct TxSubmitter {
    rpc: Arc<RpcClient>,
    jito_client: Arc<reqwest::Client>,
    jito_config: JitoConfig,
}

impl TxSubmitter {
    pub fn new(rpc: Arc<RpcClient>, jito_config: JitoConfig) -> Self {
        Self {
            rpc,
            jito_client: Arc::new(reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap()),
            jito_config,
        }
    }

    /// Submit via both Jito bundle and RPC simultaneously; first confirmation wins
    pub async fn submit_dual(&self, tx: &Transaction, is_emergency: bool) -> Result<SubmitResult> {
        let encoded = bincode::serialize(tx)
            .map_err(|e| anyhow!("TX serialization failed: {e}"))?;
        let b58 = bs58::encode(&encoded).into_string();

        let rpc_future = self.submit_rpc(tx);
        let jito_future = if self.jito_config.enabled {
            Some(self.submit_jito(&b58, is_emergency))
        } else {
            None
        };

        match jito_future {
            Some(jito_fut) => {
                tokio::select! {
                    result = rpc_future => result,
                    result = jito_fut => result,
                }
            }
            None => rpc_future.await,
        }
    }

    async fn submit_rpc(&self, tx: &Transaction) -> Result<SubmitResult> {
        let sig = self.rpc
            .send_and_confirm_transaction_with_spinner_and_commitment(
                tx,
                CommitmentConfig::confirmed(),
            )
            .await
            .map_err(|e| anyhow!("RPC submit failed: {e}"))?;

        Ok(SubmitResult {
            signature: sig,
            confirmed: true,
            via_jito: false,
            slot: None,
        })
    }

    async fn submit_jito(&self, encoded_b58: &str, is_emergency: bool) -> Result<SubmitResult> {
        let bundle_id = crate::jito_tip::submit_bundle(
            &self.jito_client,
            &self.jito_config.block_engine_url,
            vec![encoded_b58.to_string()],
        ).await?;

        // Wait for bundle landing confirmation (poll)
        for _ in 0..20 {
            tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
            if let Ok(status) = self.check_bundle_status(&bundle_id).await {
                if status {
                    return Ok(SubmitResult {
                        signature: Signature::default(),
                        confirmed: true,
                        via_jito: true,
                        slot: None,
                    });
                }
            }
        }

        Err(anyhow!("Jito bundle not landed within 5s"))
    }

    async fn check_bundle_status(&self, bundle_id: &str) -> Result<bool> {
        let resp: serde_json::Value = self.jito_client
            .post(format!("{}/api/v1/bundles", self.jito_config.block_engine_url))
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "getBundleStatuses",
                "params": [[bundle_id]]
            }))
            .send().await?
            .json().await?;

        let status = resp["result"]["value"][0]["confirmation_status"]
            .as_str()
            .unwrap_or("");
        Ok(status == "confirmed" || status == "finalized")
    }
}

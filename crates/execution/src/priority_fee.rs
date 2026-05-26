use anyhow::Result;
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_client::rpc_config::RpcSimulateTransactionConfig;
use core_config::schema::PriorityFeeConfig;

/// Compute adaptive priority fee from recent slot statistics
pub async fn compute_adaptive(
    rpc: &RpcClient,
    config: &PriorityFeeConfig,
    is_emergency: bool,
) -> u64 {
    match compute_from_recent_fees(rpc, config).await {
        Ok(fee) => {
            if is_emergency {
                let emergency = (fee as f64 * config.emergency_multiplier) as u64;
                tracing::info!(fee, emergency, "Emergency priority fee computed");
                emergency
            } else {
                fee
            }
        }
        Err(e) => {
            tracing::warn!("Priority fee fetch failed ({e}), using base: {}", config.base_microlamports);
            config.base_microlamports
        }
    }
}

async fn compute_from_recent_fees(
    rpc: &RpcClient,
    config: &PriorityFeeConfig,
) -> Result<u64> {
    let fees = rpc.get_recent_prioritization_fees(&[]).await?;

    if fees.is_empty() {
        return Ok(config.base_microlamports);
    }

    let mut vals: Vec<u64> = fees.iter().map(|f| f.prioritization_fee).collect();
    vals.sort_unstable();

    // Take the configured percentile
    let idx = (vals.len() as f64 * config.percentile_target as f64 / 100.0) as usize;
    let idx = idx.min(vals.len() - 1);
    let fee = vals[idx].max(config.base_microlamports);

    tracing::debug!(fee, percentile = config.percentile_target, "Priority fee computed");
    Ok(fee)
}

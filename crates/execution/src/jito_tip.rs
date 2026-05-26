use anyhow::Result;
use core_config::schema::JitoConfig;
use solana_sdk::{
    instruction::Instruction,
    pubkey::Pubkey,
    system_instruction,
};
use rand::seq::SliceRandom;
use chain_solana::program_ids::JITO_TIP_ACCOUNTS;

/// Compute adaptive Jito tip based on recent landed bundle tips
pub fn compute_tip(config: &JitoConfig, is_emergency: bool) -> u64 {
    let base = config.base_tip_lamports;
    let tip = if is_emergency {
        (base as f64 * config.emergency_multiplier) as u64
    } else {
        (base as f64 * config.dynamic_multiplier) as u64
    };
    tip.clamp(config.min_tip_lamports, config.max_tip_lamports)
}

/// Build a Jito tip instruction (transfer to a random tip account)
pub fn tip_instruction(from: &Pubkey, tip_lamports: u64) -> Instruction {
    let tip_account = JITO_TIP_ACCOUNTS
        .choose(&mut rand::thread_rng())
        .copied()
        .unwrap_or(JITO_TIP_ACCOUNTS[0]);
    system_instruction::transfer(from, &tip_account, tip_lamports)
}

/// Submit a bundle to Jito block engine
pub async fn submit_bundle(
    client: &reqwest::Client,
    block_engine_url: &str,
    transactions: Vec<String>, // base58-encoded signed transactions
) -> Result<String> {
    let bundle = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "sendBundle",
        "params": [transactions]
    });

    let resp: serde_json::Value = client
        .post(format!("{block_engine_url}/api/v1/bundles"))
        .json(&bundle)
        .send()
        .await?
        .json()
        .await?;

    if let Some(err) = resp.get("error") {
        return Err(anyhow::anyhow!("Jito bundle error: {err}"));
    }

    let bundle_id = resp["result"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("No bundle_id in Jito response"))?
        .to_string();

    tracing::info!(bundle_id, "Jito bundle submitted");
    Ok(bundle_id)
}

use anyhow::Result;
use reqwest::Client;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct GoPlusResult {
    pub is_honeypot: bool,
    pub is_mintable: bool,
    pub is_freeze_authority_set: bool,
    pub owner_percentage: f64,
    pub can_take_back_ownership: bool,
}

/// GoPlus Security API check with timeout
pub async fn check(
    client: &Client,
    mint: &str,
    timeout_ms: u64,
) -> Result<GoPlusResult> {
    let resp = tokio::time::timeout(
        Duration::from_millis(timeout_ms),
        client
            .get(format!("https://api.gopluslabs.io/api/v1/solana/token_security/{mint}"))
            .send()
    )
    .await
    .map_err(|_| anyhow::anyhow!("GoPlus timeout after {timeout_ms}ms"))??;

    let json: serde_json::Value = resp.json().await?;
    let result = &json["result"][mint];

    if result.is_null() {
        return Err(anyhow::anyhow!("GoPlus: no data for mint {mint}"));
    }

    Ok(GoPlusResult {
        is_honeypot: result["is_honeypot"].as_str().unwrap_or("0") == "1",
        is_mintable: result["mintable"].as_str().unwrap_or("0") == "1",
        is_freeze_authority_set: result["freeze_authority"].as_str()
            .map(|s| !s.is_empty() && s != "0")
            .unwrap_or(false),
        owner_percentage: result["owner_percent"].as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        can_take_back_ownership: result["can_take_back_ownership"].as_str().unwrap_or("0") == "1",
    })
}

use anyhow::{anyhow, Result};
use rust_decimal::Decimal;
use serde::Deserialize;

/// Jupiter V6 quote and swap API client
pub struct JupiterClient {
    client: reqwest::Client,
    base_url: String,
}

#[derive(Deserialize, Debug)]
pub struct QuoteResponse {
    #[serde(rename = "inAmount")]
    pub in_amount: String,
    #[serde(rename = "outAmount")]
    pub out_amount: String,
    #[serde(rename = "priceImpactPct")]
    pub price_impact_pct: String,
    #[serde(rename = "routePlan")]
    pub route_plan: Vec<serde_json::Value>,
    pub other_amount_threshold: String,
}

impl JupiterClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap(),
            base_url: "https://quote-api.jup.ag/v6".to_string(),
        }
    }

    /// Get a quote for swapping `amount_lamports` of WSOL to `output_mint`
    pub async fn quote_sol_to_token(
        &self,
        output_mint: &str,
        amount_lamports: u64,
        slippage_bps: u16,
    ) -> Result<QuoteResponse> {
        const WSOL: &str = "So11111111111111111111111111111111111111112";

        let resp = self.client
            .get(format!("{}/quote", self.base_url))
            .query(&[
                ("inputMint", WSOL),
                ("outputMint", output_mint),
                ("amount", &amount_lamports.to_string()),
                ("slippageBps", &slippage_bps.to_string()),
                ("onlyDirectRoutes", "true"),
            ])
            .send()
            .await?
            .error_for_status()?
            .json::<QuoteResponse>()
            .await?;

        Ok(resp)
    }

    /// Get a swap transaction for the given quote
    pub async fn swap_transaction(
        &self,
        quote: &QuoteResponse,
        user_pubkey: &str,
        priority_fee_lamports: u64,
    ) -> Result<String> {
        let body = serde_json::json!({
            "quoteResponse": quote,
            "userPublicKey": user_pubkey,
            "wrapAndUnwrapSol": true,
            "computeUnitPriceMicroLamports": priority_fee_lamports,
            "dynamicComputeUnitLimit": true,
        });

        let resp: serde_json::Value = self.client
            .post(format!("{}/swap", self.base_url))
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        resp["swapTransaction"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow!("No swapTransaction in response"))
    }

    /// Compute price impact for a given position size
    pub async fn check_price_impact(
        &self,
        mint: &str,
        sol_lamports: u64,
    ) -> Result<Decimal> {
        let quote = self.quote_sol_to_token(mint, sol_lamports, 100).await?;
        let impact: Decimal = quote.price_impact_pct.parse()
            .map_err(|_| anyhow!("Invalid price impact"))?;
        Ok(impact * Decimal::from(100)) // Convert to percentage
    }
}

impl Default for JupiterClient {
    fn default() -> Self { Self::new() }
}

use anyhow::{anyhow, Result};
use rust_decimal::Decimal;
use std::sync::Arc;
use parking_lot::RwLock;
use chrono::{DateTime, Utc};

/// Multi-source SOL/USD price cascade
/// Priority: Jupiter → CoinGecko → Binance → Kraken
/// Keeps last known good value if all sources fail.
#[derive(Clone)]
pub struct PriceFeed {
    inner: Arc<RwLock<PriceFeedInner>>,
    client: reqwest::Client,
}

struct PriceFeedInner {
    sol_usd: Decimal,
    last_updated: DateTime<Utc>,
    source: &'static str,
    failure_count: u32,
}

impl PriceFeed {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(PriceFeedInner {
                sol_usd: Decimal::ZERO,
                last_updated: Utc::now(),
                source: "none",
                failure_count: 0,
            })),
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap(),
        }
    }

    /// Returns current SOL/USD price. Returns last known if fresh enough.
    pub fn sol_usd(&self) -> Decimal {
        self.inner.read().sol_usd
    }

    pub fn is_stale(&self) -> bool {
        let age = Utc::now() - self.inner.read().last_updated;
        age.num_seconds() > 300 // stale after 5 min
    }

    /// Run the update cascade. Called on a 60s interval.
    pub async fn update(&self) -> Result<()> {
        let result = self.try_jupiter().await
            .or_else(|e| {
                tracing::warn!("Jupiter price failed: {e}, trying CoinGecko");
                futures_util::future::ready(Err(e))
            });

        // Sequential cascade: Jupiter -> CoinGecko -> Binance -> Kraken
        let (price, source) = match self.try_jupiter().await {
            Ok(p) => (p, "jupiter"),
            Err(e) => {
                tracing::warn!("Jupiter price error: {e}");
                match self.try_coingecko().await {
                    Ok(p) => (p, "coingecko"),
                    Err(e) => {
                        tracing::warn!("CoinGecko price error: {e}");
                        match self.try_binance().await {
                            Ok(p) => (p, "binance"),
                            Err(e) => {
                                tracing::warn!("Binance price error: {e}");
                                match self.try_kraken().await {
                                    Ok(p) => (p, "kraken"),
                                    Err(e) => {
                                        tracing::error!("All price sources failed: {e}");
                                        let mut inner = self.inner.write();
                                        inner.failure_count += 1;
                                        // Keep last known good value
                                        return if inner.sol_usd.is_zero() {
                                            Err(anyhow!("No price source available and no cached value"))
                                        } else {
                                            tracing::warn!(
                                                "Using stale price ${} from {} (failure #{})",
                                                inner.sol_usd, inner.source, inner.failure_count
                                            );
                                            Ok(())
                                        };
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };

        let mut inner = self.inner.write();
        inner.sol_usd = price;
        inner.last_updated = Utc::now();
        inner.source = source;
        inner.failure_count = 0;
        tracing::debug!("SOL/USD updated: ${price} (source: {source})");
        Ok(())
    }

    async fn try_jupiter(&self) -> Result<Decimal> {
        let resp: serde_json::Value = self.client
            .get("https://price.jup.ag/v6/price?ids=SOL")
            .send().await?
            .json().await?;
        let price = resp["data"]["SOL"]["price"]
            .as_f64()
            .ok_or_else(|| anyhow!("Jupiter: no price field"))?;
        Ok(Decimal::try_from(price)?)
    }

    async fn try_coingecko(&self) -> Result<Decimal> {
        let resp: serde_json::Value = self.client
            .get("https://api.coingecko.com/api/v3/simple/price?ids=solana&vs_currencies=usd")
            .send().await?
            .json().await?;
        let price = resp["solana"]["usd"]
            .as_f64()
            .ok_or_else(|| anyhow!("CoinGecko: no price field"))?;
        Ok(Decimal::try_from(price)?)
    }

    async fn try_binance(&self) -> Result<Decimal> {
        let resp: serde_json::Value = self.client
            .get("https://api.binance.com/api/v3/ticker/price?symbol=SOLUSDT")
            .send().await?
            .json().await?;
        let price_str = resp["price"]
            .as_str()
            .ok_or_else(|| anyhow!("Binance: no price field"))?;
        Ok(price_str.parse()?)
    }

    async fn try_kraken(&self) -> Result<Decimal> {
        let resp: serde_json::Value = self.client
            .get("https://api.kraken.com/0/public/Ticker?pair=SOLUSD")
            .send().await?
            .json().await?;
        let price_str = resp["result"]["SOLUSD"]["c"][0]
            .as_str()
            .ok_or_else(|| anyhow!("Kraken: no price field"))?;
        Ok(price_str.parse()?)
    }

    /// Convert SOL lamports to USD
    pub fn lamports_to_usd(&self, lamports: u64) -> Decimal {
        let sol = Decimal::from(lamports) / Decimal::from(1_000_000_000u64);
        sol * self.sol_usd()
    }

    /// Convert USD to SOL (in lamports)
    pub fn usd_to_lamports(&self, usd: Decimal) -> u64 {
        let price = self.sol_usd();
        if price.is_zero() { return 0; }
        let sol = usd / price;
        let lamports = sol * Decimal::from(1_000_000_000u64);
        lamports.to_u64().unwrap_or(0)
    }

    /// Convert USD to SOL decimal
    pub fn usd_to_sol(&self, usd: Decimal) -> Decimal {
        let price = self.sol_usd();
        if price.is_zero() { return Decimal::ZERO; }
        usd / price
    }

    /// Start the background refresh task
    pub fn spawn_updater(self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(
                tokio::time::Duration::from_secs(60)
            );
            loop {
                interval.tick().await;
                if let Err(e) = self.update().await {
                    tracing::error!("Price feed update failed: {e}");
                }
            }
        })
    }
}

impl Default for PriceFeed {
    fn default() -> Self { Self::new() }
}

// Bring in trait for Decimal::to_u64
use rust_decimal::prelude::ToPrimitive;

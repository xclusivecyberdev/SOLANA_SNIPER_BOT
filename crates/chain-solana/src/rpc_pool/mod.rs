use anyhow::{anyhow, Result};
use std::sync::Arc;
use parking_lot::RwLock;
use chrono::{DateTime, Utc};
use solana_client::nonblocking::rpc_client::RpcClient;
use core_config::schema::RpcProvider;

#[derive(Debug, Clone)]
struct ProviderState {
    provider: RpcProvider,
    consecutive_errors: u32,
    last_success: DateTime<Utc>,
    cooldown_until: Option<DateTime<Utc>>,
}

impl ProviderState {
    fn is_available(&self) -> bool {
        match self.cooldown_until {
            Some(until) => Utc::now() > until,
            None => true,
        }
    }
}

/// Multi-provider RPC pool with circuit breakers
#[derive(Clone)]
pub struct RpcPool {
    inner: Arc<RwLock<RpcPoolInner>>,
    max_errors: u32,
    cooldown_secs: u64,
}

struct RpcPoolInner {
    providers: Vec<ProviderState>,
    current_idx: usize,
}

impl RpcPool {
    pub fn new(providers: Vec<RpcProvider>, max_errors: u32, cooldown_secs: u64) -> Self {
        let states = providers.into_iter().map(|p| ProviderState {
            provider: p,
            consecutive_errors: 0,
            last_success: Utc::now(),
            cooldown_until: None,
        }).collect();

        Self {
            inner: Arc::new(RwLock::new(RpcPoolInner {
                providers: states,
                current_idx: 0,
            })),
            max_errors,
            cooldown_secs,
        }
    }

    pub fn current_client(&self) -> Result<Arc<RpcClient>> {
        let inner = self.inner.read();
        let providers = &inner.providers;
        let n = providers.len();
        if n == 0 {
            return Err(anyhow!("No RPC providers configured"));
        }

        // Find the first available provider starting from current_idx
        for i in 0..n {
            let idx = (inner.current_idx + i) % n;
            if providers[idx].is_available() {
                let url = if let Some(token) = &providers[idx].provider.token {
                    format!("{}?api-key={}", providers[idx].provider.http_url, token)
                } else {
                    providers[idx].provider.http_url.clone()
                };
                return Ok(Arc::new(RpcClient::new(url)));
            }
        }
        Err(anyhow!("All RPC providers are in cooldown"))
    }

    pub fn report_success(&self) {
        let mut inner = self.inner.write();
        let idx = inner.current_idx;
        if let Some(p) = inner.providers.get_mut(idx) {
            p.consecutive_errors = 0;
            p.last_success = Utc::now();
            p.cooldown_until = None;
        }
    }

    pub fn report_error(&self) {
        let mut inner = self.inner.write();
        let n = inner.providers.len();
        let idx = inner.current_idx;

        if let Some(p) = inner.providers.get_mut(idx) {
            p.consecutive_errors += 1;
            tracing::warn!(
                provider = p.provider.name,
                errors = p.consecutive_errors,
                "RPC provider error"
            );
            if p.consecutive_errors >= self.max_errors {
                let until = Utc::now() + chrono::Duration::seconds(self.cooldown_secs as i64);
                tracing::error!(
                    provider = p.provider.name,
                    cooldown_until = %until,
                    "RPC provider entering cooldown"
                );
                p.cooldown_until = Some(until);
                // Rotate to next provider
                inner.current_idx = (idx + 1) % n;
            }
        }
    }

    pub fn provider_statuses(&self) -> Vec<serde_json::Value> {
        let inner = self.inner.read();
        inner.providers.iter().map(|p| serde_json::json!({
            "name": p.provider.name,
            "available": p.is_available(),
            "consecutive_errors": p.consecutive_errors,
            "last_success": p.last_success.to_rfc3339(),
            "cooldown_until": p.cooldown_until.map(|d| d.to_rfc3339()),
        })).collect()
    }
}

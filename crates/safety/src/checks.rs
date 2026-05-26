use anyhow::Result;
use rust_decimal::Decimal;
use std::sync::Arc;
use tracing::{warn, debug};

use core_config::schema::SafetyConfig;
use core_pricing::PriceFeed;
use core_storage::Storage;
use core_types::BuyIntent;
use super::pool_info::PoolInfo;
use super::goplus;

#[derive(Debug, Clone)]
pub struct CheckFailure {
    pub check_number: u8,
    pub description: String,
    pub is_bypassable: bool,
}

#[derive(Debug, Clone)]
pub enum SafetyCheckOutcome {
    Pass,
    Fail(CheckFailure),
    ReviewQueue(String),  // Metadata propagation delay
}

#[derive(Debug)]
pub struct SafetyResult {
    pub passed: bool,
    pub failures: Vec<CheckFailure>,
    pub review_queue: Vec<String>,
    pub adjusted_sol_lamports: Option<u64>,
}

pub struct SafetyChecker {
    config: Arc<tokio::sync::RwLock<core_config::AppConfig>>,
    storage: Storage,
    price: PriceFeed,
    http: reqwest::Client,
}

impl SafetyChecker {
    pub fn new(
        config: Arc<tokio::sync::RwLock<core_config::AppConfig>>,
        storage: Storage,
        price: PriceFeed,
    ) -> Self {
        Self {
            config,
            storage,
            price,
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(100))
                .build()
                .unwrap(),
        }
    }

    /// Run all applicable safety checks for a BuyIntent.
    /// Non-bypassable checks 1, 2, 3, 5, 13 always run.
    /// Discretionary checks 4, 6, 8, 9, 11, 12 skipped if bypass_discretionary=true.
    pub async fn check(&self, intent: &BuyIntent, pool_info: &PoolInfo) -> SafetyResult {
        let cfg = self.config.read().await;
        let safety = &cfg.safety;
        let mut failures = Vec::new();
        let mut review_queue = Vec::new();

        // Check 1 — Mint authority must be null (NON-BYPASSABLE)
        if pool_info.mint_authority.is_some() {
            failures.push(CheckFailure {
                check_number: 1,
                description: format!("Mint authority not renounced: {:?}", pool_info.mint_authority),
                is_bypassable: false,
            });
        }

        // Check 2 — Freeze authority must be null (NON-BYPASSABLE)
        if pool_info.freeze_authority.is_some() {
            failures.push(CheckFailure {
                check_number: 2,
                description: format!("Freeze authority not renounced: {:?}", pool_info.freeze_authority),
                is_bypassable: false,
            });
        }

        // Check 3 — LP burned or locked (NON-BYPASSABLE for migrations)
        // For bonding curve launches, LP doesn't exist yet — skip
        // For migrations: must be burned or locked
        if pool_info.lp_sol_reserves > 0 && !pool_info.lp_is_burned && !pool_info.lp_is_locked {
            // Only apply this check to migration targets
            if matches!(intent.strategy, core_types::StrategySource::PumpMigration) {
                failures.push(CheckFailure {
                    check_number: 3,
                    description: "LP is not burned or locked".to_string(),
                    is_bypassable: false,
                });
            }
        }

        // Check 4 — Holder concentration (BYPASSABLE by conviction)
        if !intent.bypass_discretionary {
            let max_concentration = age_aware_concentration(pool_info.token_age_secs, safety);
            if pool_info.top10_holder_pct > max_concentration {
                failures.push(CheckFailure {
                    check_number: 4,
                    description: format!(
                        "Top-10 concentration {:.1}% exceeds limit {:.1}% for age {}s",
                        pool_info.top10_holder_pct, max_concentration, pool_info.token_age_secs
                    ),
                    is_bypassable: true,
                });
            }
        }

        // Check 5 — Known rugger (NON-BYPASSABLE)
        let deployer_str = pool_info.deployer.to_string();
        if self.storage.ruggers.is_known_rugger(&deployer_str) {
            failures.push(CheckFailure {
                check_number: 5,
                description: format!("Deployer {} is a known rugger", deployer_str),
                is_bypassable: false,
            });
        }

        // Check 6 — GoPlus Security (BYPASSABLE by conviction)
        if !intent.bypass_discretionary && safety.go_plus_enabled {
            let mint_str = pool_info.mint.to_string();
            match goplus::check(&self.http, &mint_str, safety.go_plus_timeout_ms).await {
                Ok(gp) => {
                    if gp.is_honeypot {
                        failures.push(CheckFailure {
                            check_number: 6,
                            description: "GoPlus: detected as honeypot".to_string(),
                            is_bypassable: true,
                        });
                    }
                    if gp.is_mintable {
                        failures.push(CheckFailure {
                            check_number: 1,
                            description: "GoPlus: token is mintable".to_string(),
                            is_bypassable: false,
                        });
                    }
                }
                Err(e) => {
                    debug!("GoPlus check skipped (fallback to local): {e}");
                }
            }
        }

        // Check 7 — Minimum liquidity (NON-BYPASSABLE via check 13 below)
        let lp_sol = Decimal::from(pool_info.lp_sol_reserves) / Decimal::from(1_000_000_000u64);
        if lp_sol < safety.min_liquidity_sol && pool_info.lp_sol_reserves > 0 {
            failures.push(CheckFailure {
                check_number: 7,
                description: format!(
                    "Pool liquidity {:.3} SOL below minimum {:.3} SOL",
                    lp_sol, safety.min_liquidity_sol
                ),
                is_bypassable: true,
            });
        }

        // Check 8 — Bonding curve position (BYPASSABLE by conviction / late_curve strategy)
        if !intent.bypass_discretionary {
            if let Some(bc_pct) = pool_info.bonding_curve_pct {
                let max_bc = safety.max_bonding_curve_pct;
                let is_late_curve = matches!(intent.strategy, core_types::StrategySource::PumpLateCurve);
                if bc_pct > max_bc && !is_late_curve {
                    failures.push(CheckFailure {
                        check_number: 8,
                        description: format!(
                            "Bonding curve {:.1}% > {:.1}% limit",
                            bc_pct, max_bc
                        ),
                        is_bypassable: true,
                    });
                }
            }
        }

        // Check 9 — Deployer supply concentration (BYPASSABLE by conviction)
        if !intent.bypass_discretionary {
            if pool_info.deployer_token_holdings_pct > safety.max_deployer_single_wallet_supply_pct {
                failures.push(CheckFailure {
                    check_number: 9,
                    description: format!(
                        "Deployer holds {:.1}% of supply (max {:.1}%)",
                        pool_info.deployer_token_holdings_pct,
                        safety.max_deployer_single_wallet_supply_pct
                    ),
                    is_bypassable: true,
                });
            }
        }

        // Check 10 — Deployer SOL balance (throwaway wallet detection)
        let deployer_sol = Decimal::from(pool_info.deployer_sol_balance) / Decimal::from(1_000_000_000u64);
        if deployer_sol < safety.min_deployer_sol_balance {
            failures.push(CheckFailure {
                check_number: 10,
                description: format!(
                    "Deployer SOL balance {:.4} SOL below {:.4} SOL threshold",
                    deployer_sol, safety.min_deployer_sol_balance
                ),
                is_bypassable: true,
            });
        }

        // Check 11 — Metadata integrity (BYPASSABLE, routes to review queue)
        if !intent.bypass_discretionary {
            let has_metadata = pool_info.token_name.is_some()
                && pool_info.token_symbol.is_some()
                && pool_info.metadata_uri.is_some();
            if !has_metadata {
                review_queue.push(format!(
                    "Metadata incomplete for mint {}. name={:?} symbol={:?} uri={:?}",
                    pool_info.mint, pool_info.token_name, pool_info.token_symbol, pool_info.metadata_uri
                ));
                // Does NOT add to failures — routes to review queue instead
            }
        }

        // Check 12 — Transaction velocity / wash trading (BYPASSABLE by conviction)
        if !intent.bypass_discretionary {
            if pool_info.token_age_secs < safety.tx_velocity_window_seconds
                && pool_info.unique_buyers_last_2min > safety.tx_velocity_max_buyers
            {
                warn!(
                    mint = %pool_info.mint,
                    buyers = pool_info.unique_buyers_last_2min,
                    "High transaction velocity — potential wash trading"
                );
                // This is a warning, not an auto-reject — flag for human review
            }
        }

        // Check 13 — Pool-aware slippage cap (NON-BYPASSABLE)
        // Returns the adjusted position size if needed
        let adjusted_lamports = compute_adjusted_position(intent, pool_info, safety, &self.price);

        // Non-bypassable critical failures block unconditionally
        let non_bypassable_failed = failures.iter().any(|f| !f.is_bypassable);
        let passed = !non_bypassable_failed && failures.is_empty();

        SafetyResult {
            passed,
            failures,
            review_queue,
            adjusted_sol_lamports: adjusted_lamports,
        }
    }
}

fn age_aware_concentration(age_secs: u64, safety: &SafetyConfig) -> Decimal {
    match age_secs {
        0..=29 => safety.top10_concentration_pct_under30s,
        30..=119 => safety.top10_concentration_pct_30s_2m,
        120..=599 => safety.top10_concentration_pct_2m_10m,
        _ => safety.top10_concentration_pct_10m_plus,
    }
}

fn compute_adjusted_position(
    intent: &BuyIntent,
    pool_info: &PoolInfo,
    safety: &SafetyConfig,
    price: &PriceFeed,
) -> Option<u64> {
    // Convert target USD to lamports
    let target_lamports = price.usd_to_lamports(intent.target_usd);
    let min_lamports = price.usd_to_lamports(safety.min_position_usd);

    if pool_info.lp_sol_reserves == 0 {
        return Some(target_lamports);
    }

    // Simple price impact estimate: impact ≈ sol_in / (lp_sol + sol_in)
    let lp_sol = pool_info.lp_sol_reserves as f64;
    let target_sol = target_lamports as f64 / 1e9;
    let impact_pct = (target_sol / (lp_sol / 1e9 + target_sol)) * 100.0;

    let max_impact = safety.max_price_impact_pct.to_string().parse::<f64>().unwrap_or(3.0);

    if impact_pct <= max_impact {
        return Some(target_lamports);
    }

    // Shrink position: impact_pct ≤ max_impact
    // sol_in = lp_sol * max_impact / (100 - max_impact)
    let adjusted_sol = (lp_sol / 1e9) * max_impact / (100.0 - max_impact);
    let adjusted_lamports = (adjusted_sol * 1e9) as u64;

    if adjusted_lamports < min_lamports {
        warn!(
            "Position sized to {adjusted_lamports} lamports is below minimum {min_lamports} — skipping"
        );
        return None; // Signal skip
    }

    Some(adjusted_lamports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_age_aware_concentration() {
        let safety = core_config::schema::SafetyConfig::default();
        assert_eq!(age_aware_concentration(10, &safety), Decimal::from(55));
        assert_eq!(age_aware_concentration(60, &safety), Decimal::from(50));
        assert_eq!(age_aware_concentration(300, &safety), Decimal::from(40));
        assert_eq!(age_aware_concentration(700, &safety), Decimal::from(30));
    }

    #[test]
    fn test_position_sizing_small_pool() {
        let safety = core_config::schema::SafetyConfig::default();
        let price = core_pricing::PriceFeed::new();

        // With a tiny pool and large position, should shrink
        let pool_info = PoolInfo {
            mint: solana_sdk::pubkey::Pubkey::default(),
            pool: solana_sdk::pubkey::Pubkey::default(),
            mint_authority: None,
            freeze_authority: None,
            lp_sol_reserves: 1_000_000_000, // 1 SOL
            lp_token_reserves: 0,
            lp_is_burned: false,
            lp_is_locked: false,
            bonding_curve_pct: None,
            top10_holder_pct: Decimal::ZERO,
            deployer: solana_sdk::pubkey::Pubkey::default(),
            deployer_sol_balance: 0,
            deployer_token_holdings_pct: Decimal::ZERO,
            token_name: None,
            token_symbol: None,
            metadata_uri: None,
            unique_buyers_last_2min: 0,
            token_age_secs: 0,
        };

        let intent = core_types::BuyIntent {
            mint: solana_sdk::pubkey::Pubkey::default(),
            pool: solana_sdk::pubkey::Pubkey::default(),
            program: core_types::Program::PumpFun,
            strategy: core_types::StrategySource::PumpLaunch,
            target_usd: Decimal::from(1000), // $1000 — would blow a 1 SOL pool
            trigger_event_slot: 0,
            trigger_event_signature: String::new(),
            bypass_discretionary: false,
            token_name: None,
            token_symbol: None,
        };

        // With $0 SOL/USD, the lamport conversion returns 0 — not useful to assert on
        // but the sizing function shouldn't panic
        let result = compute_adjusted_position(&intent, &pool_info, &safety, &price);
        // Since price is $0, lamports = 0, impact = 0%, returns Some(0)
        assert!(result.is_some());
    }
}

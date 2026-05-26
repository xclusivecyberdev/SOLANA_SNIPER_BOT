use serde::{Deserialize, Serialize};
use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotMode {
    Dry,
    Shadow,
    Live,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategyConfig {
    pub enabled: bool,
    pub position_size_usd: Decimal,
    pub max_concurrent_positions: u32,
    pub daily_sol_loss_limit: Decimal,
    pub max_buys_per_hour: u32,
    pub pre_buy_stall_sell: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExitConfig {
    pub hard_stop_loss_pct: Decimal,
    pub trailing_stop_pct: Option<Decimal>,
    pub tp_tiers: Vec<TpTierConfig>,
    pub profit_lock_floors: Vec<ProfitLockFloor>,
    pub safety_floor_activation_pct: Decimal,
    pub safety_floor_level_pct: Decimal,
    pub time_based_exit_minutes: u64,
    pub time_based_exit_min_pnl_pct: Decimal,
    pub time_based_exit_max_pnl_pct: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TpTierConfig {
    pub trigger_multiplier: Decimal,
    pub sell_pct: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfitLockFloor {
    pub peak_trigger_pct: Decimal,
    pub floor_pct: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreatEngineConfig {
    pub signal_weights: SignalWeights,
    pub action_thresholds: ActionThresholds,
    pub activity_freeze_seconds_by_age: ActivityFreezeThresholds,
    pub enable_social_signal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalWeights {
    pub dev_wallet: u8,
    pub top_holder: u8,
    pub liquidity_pool: u8,
    pub tx_pattern: u8,
    pub bonding_curve: u8,
    pub activity_freeze: u8,
    pub social_decay: u8,
}

impl Default for SignalWeights {
    fn default() -> Self {
        Self {
            dev_wallet: 35,
            top_holder: 25,
            liquidity_pool: 20,
            tx_pattern: 15,
            bonding_curve: 10,
            activity_freeze: 12,
            social_decay: 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionThresholds {
    pub reduce_25_pct_score: u8,
    pub reduce_50_pct_score: u8,
    pub reduce_75_pct_score: u8,
    pub immediate_exit_score: u8,
}

impl Default for ActionThresholds {
    fn default() -> Self {
        Self {
            reduce_25_pct_score: 31,
            reduce_50_pct_score: 60,
            reduce_75_pct_score: 80,
            immediate_exit_score: 90,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityFreezeThresholds {
    /// No buy/sell movement for this many seconds for positions < 2 min old
    pub young_freeze_seconds: u64,
    /// For positions 2–5 min old
    pub mid_freeze_seconds: u64,
    /// For positions > 5 min old
    pub old_freeze_seconds: u64,
}

impl Default for ActivityFreezeThresholds {
    fn default() -> Self {
        Self {
            young_freeze_seconds: 20,
            mid_freeze_seconds: 12,
            old_freeze_seconds: 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafetyConfig {
    pub top10_concentration_pct_under30s: Decimal,
    pub top10_concentration_pct_30s_2m: Decimal,
    pub top10_concentration_pct_2m_10m: Decimal,
    pub top10_concentration_pct_10m_plus: Decimal,
    pub min_liquidity_sol: Decimal,
    pub max_bonding_curve_pct: Decimal,
    pub max_price_impact_pct: Decimal,
    pub min_position_usd: Decimal,
    pub go_plus_enabled: bool,
    pub go_plus_timeout_ms: u64,
    pub max_deployer_single_wallet_supply_pct: Decimal,
    pub min_deployer_sol_balance: Decimal,
    pub tx_velocity_window_seconds: u64,
    pub tx_velocity_max_buyers: u32,
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self {
            top10_concentration_pct_under30s: Decimal::from(55),
            top10_concentration_pct_30s_2m: Decimal::from(50),
            top10_concentration_pct_2m_10m: Decimal::from(40),
            top10_concentration_pct_10m_plus: Decimal::from(30),
            min_liquidity_sol: Decimal::from(5),
            max_bonding_curve_pct: Decimal::from(80),
            max_price_impact_pct: Decimal::from(3),
            min_position_usd: Decimal::from(10),
            go_plus_enabled: true,
            go_plus_timeout_ms: 50,
            max_deployer_single_wallet_supply_pct: Decimal::from(15),
            min_deployer_sol_balance: Decimal::new(5, 2),
            tx_velocity_window_seconds: 120,
            tx_velocity_max_buyers: 200,
        }
    }
}

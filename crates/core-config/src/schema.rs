use serde::{Deserialize, Serialize};
use rust_decimal::Decimal;
use core_types::config_types::*;
use core_types::BotMode;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub bot: BotConfig,
    pub rpc: RpcConfig,
    pub jito: JitoConfig,
    pub priority_fee: PriorityFeeConfig,
    pub strategies: StrategiesConfig,
    pub exit: ExitConfig,
    pub threat_engine: ThreatEngineConfig,
    pub safety: SafetyConfig,
    pub telegram: TelegramConfig,
    pub notifications: NotificationConfig,
    pub wallet: WalletConfig,
    pub session: SessionConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotConfig {
    pub mode: BotMode,
    pub log_level: String,
    pub data_dir: String,
    pub heartbeat_interval_secs: u64,
    pub main_wallet_address: Option<String>,
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            mode: BotMode::Dry,
            log_level: "info".to_string(),
            data_dir: "data".to_string(),
            heartbeat_interval_secs: 10,
            main_wallet_address: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcConfig {
    pub providers: Vec<RpcProvider>,
    pub yellowstone_endpoint: String,
    pub yellowstone_token: String,
    pub max_consecutive_errors: u32,
    pub cooldown_secs: u64,
    pub heartbeat_interval_secs: u64,
    pub staleness_threshold_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcProvider {
    pub name: String,
    pub http_url: String,
    pub ws_url: Option<String>,
    pub token: Option<String>,
    pub weight: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JitoConfig {
    pub enabled: bool,
    pub block_engine_url: String,
    pub auth_keypair_path: Option<String>,
    pub base_tip_lamports: u64,
    pub dynamic_multiplier: f64,
    pub emergency_multiplier: f64,
    pub min_tip_lamports: u64,
    pub max_tip_lamports: u64,
}

impl Default for JitoConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            block_engine_url: "https://amsterdam.mainnet.block-engine.jito.wtf".to_string(),
            auth_keypair_path: None,
            base_tip_lamports: 100_000,
            dynamic_multiplier: 1.5,
            emergency_multiplier: 5.0,
            min_tip_lamports: 50_000,
            max_tip_lamports: 5_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriorityFeeConfig {
    pub base_microlamports: u64,
    pub percentile_target: u8,
    pub emergency_multiplier: f64,
    pub recent_slots_window: u32,
}

impl Default for PriorityFeeConfig {
    fn default() -> Self {
        Self {
            base_microlamports: 50_000,
            percentile_target: 90,
            emergency_multiplier: 10.0,
            recent_slots_window: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategiesConfig {
    pub pump_launch: StrategyConfig,
    pub pump_migration: StrategyConfig,
    pub pump_late_curve: StrategyConfig,
    pub letsbonk_launch: StrategyConfig,
    pub raydium_new_pool: StrategyConfig,
    pub wallet_copy: StrategyConfig,
    pub conviction: StrategyConfig,
}

impl Default for StrategiesConfig {
    fn default() -> Self {
        let conservative = StrategyConfig {
            enabled: false,
            position_size_usd: Decimal::from(25),
            max_concurrent_positions: 3,
            daily_sol_loss_limit: Decimal::from(1),
            max_buys_per_hour: 10,
            pre_buy_stall_sell: false,
        };
        let aggressive = StrategyConfig {
            pre_buy_stall_sell: true,
            ..conservative.clone()
        };
        Self {
            pump_launch: aggressive.clone(),
            pump_migration: aggressive.clone(),
            pump_late_curve: StrategyConfig { enabled: false, ..conservative.clone() },
            letsbonk_launch: conservative.clone(),
            raydium_new_pool: conservative.clone(),
            wallet_copy: conservative.clone(),
            conviction: StrategyConfig { enabled: false, max_concurrent_positions: 2, ..conservative },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelegramConfig {
    pub bot_token: String,
    pub chat_id: i64,
    pub enabled: bool,
}

impl Default for TelegramConfig {
    fn default() -> Self {
        Self {
            bot_token: String::new(),
            chat_id: 0,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationConfig {
    pub on_buy: bool,
    pub on_sell: bool,
    pub on_threat_score_above: u8,
    pub on_error: bool,
    pub on_kill_switch: bool,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            on_buy: true,
            on_sell: true,
            on_threat_score_above: 60,
            on_error: true,
            on_kill_switch: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WalletConfig {
    pub encrypted_key_path: String,
    pub passphrase_file: Option<String>,
}

impl Default for WalletConfig {
    fn default() -> Self {
        Self {
            encrypted_key_path: "data/wallet.enc".to_string(),
            passphrase_file: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionConfig {
    pub profit_target_sol: Option<Decimal>,
    pub peak_drawdown_guard_pct: Option<Decimal>,
    pub daily_loss_limit_sol: Decimal,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            profit_target_sol: None,
            peak_drawdown_guard_pct: Some(Decimal::from(30)),
            daily_loss_limit_sol: Decimal::from(2),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bot: BotConfig::default(),
            rpc: RpcConfig {
                providers: vec![],
                yellowstone_endpoint: String::new(),
                yellowstone_token: String::new(),
                max_consecutive_errors: 3,
                cooldown_secs: 60,
                heartbeat_interval_secs: 30,
                staleness_threshold_secs: 30,
            },
            jito: JitoConfig::default(),
            priority_fee: PriorityFeeConfig::default(),
            strategies: StrategiesConfig::default(),
            exit: ExitConfig {
                hard_stop_loss_pct: Decimal::from(-40),
                trailing_stop_pct: None,
                tp_tiers: vec![
                    TpTierConfig { trigger_multiplier: Decimal::from(2), sell_pct: Decimal::new(25, 2) },
                    TpTierConfig { trigger_multiplier: Decimal::from(3), sell_pct: Decimal::new(25, 2) },
                    TpTierConfig { trigger_multiplier: Decimal::from(5), sell_pct: Decimal::new(25, 2) },
                ],
                profit_lock_floors: vec![
                    ProfitLockFloor { peak_trigger_pct: Decimal::from(60), floor_pct: Decimal::from(40) },
                    ProfitLockFloor { peak_trigger_pct: Decimal::from(100), floor_pct: Decimal::from(75) },
                    ProfitLockFloor { peak_trigger_pct: Decimal::from(150), floor_pct: Decimal::from(120) },
                    ProfitLockFloor { peak_trigger_pct: Decimal::from(220), floor_pct: Decimal::from(180) },
                ],
                safety_floor_activation_pct: Decimal::from(25),
                safety_floor_level_pct: Decimal::from(20),
                time_based_exit_minutes: 90,
                time_based_exit_min_pnl_pct: Decimal::from(-10),
                time_based_exit_max_pnl_pct: Decimal::from(20),
            },
            threat_engine: ThreatEngineConfig {
                signal_weights: SignalWeights::default(),
                action_thresholds: ActionThresholds::default(),
                activity_freeze_seconds_by_age: ActivityFreezeThresholds::default(),
                enable_social_signal: false,
            },
            safety: SafetyConfig::default(),
            telegram: TelegramConfig::default(),
            notifications: NotificationConfig::default(),
            wallet: WalletConfig::default(),
            session: SessionConfig::default(),
        }
    }
}

use anyhow::{anyhow, Result};
use std::path::Path;
use super::schema::AppConfig;

/// Load config from config.toml + environment overrides
pub fn load_config(config_path: &str) -> Result<AppConfig> {
    dotenvy::dotenv().ok();

    let path = Path::new(config_path);
    let config: AppConfig = if path.exists() {
        let content = std::fs::read_to_string(path)
            .map_err(|e| anyhow!("Cannot read config file {:?}: {e}", path))?;
        toml::from_str(&content)
            .map_err(|e| anyhow!("Config parse error: {e}"))?
    } else {
        tracing::warn!("No config file found at {:?}, using defaults", path);
        AppConfig::default()
    };

    // Apply environment variable overrides
    Ok(apply_env_overrides(config))
}

fn apply_env_overrides(mut config: AppConfig) -> AppConfig {
    if let Ok(val) = std::env::var("YELLOWSTONE_ENDPOINT") {
        config.rpc.yellowstone_endpoint = val;
    }
    if let Ok(val) = std::env::var("YELLOWSTONE_TOKEN") {
        config.rpc.yellowstone_token = val;
    }
    if let Ok(val) = std::env::var("TELEGRAM_BOT_TOKEN") {
        config.telegram.bot_token = val;
    }
    if let Ok(val) = std::env::var("TELEGRAM_CHAT_ID") {
        if let Ok(id) = val.parse::<i64>() {
            config.telegram.chat_id = id;
        }
    }
    if let Ok(val) = std::env::var("BOT_MODE") {
        config.bot.mode = match val.to_lowercase().as_str() {
            "live" => core_types::BotMode::Live,
            "shadow" => core_types::BotMode::Shadow,
            _ => core_types::BotMode::Dry,
        };
    }
    config
}

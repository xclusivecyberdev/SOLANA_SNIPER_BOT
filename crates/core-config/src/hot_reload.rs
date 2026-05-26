use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use super::schema::AppConfig;
use super::loader::load_config;

/// Holds the current config and can reload safe-to-change values
pub struct HotReloadWatcher {
    config_path: String,
    pub config: Arc<RwLock<AppConfig>>,
}

impl HotReloadWatcher {
    pub fn new(config_path: String, initial: AppConfig) -> Self {
        Self {
            config_path,
            config: Arc::new(RwLock::new(initial)),
        }
    }

    /// Reload safe-to-change config values without restarting.
    /// Unsafe values (RPC endpoints, wallet paths) require restart.
    pub async fn reload(&self) -> Result<Vec<String>> {
        let new_config = load_config(&self.config_path)?;
        let mut current = self.config.write().await;
        let mut changed = Vec::new();

        macro_rules! check_reload {
            ($field:expr, $new:expr, $name:expr) => {
                if $field != $new {
                    changed.push($name.to_string());
                    $field = $new;
                }
            };
        }

        // Safe to hot-reload: strategy configs, exit config, threat weights, notifications
        check_reload!(current.strategies, new_config.strategies, "strategies");
        check_reload!(current.exit, new_config.exit, "exit");
        check_reload!(current.threat_engine, new_config.threat_engine, "threat_engine");
        check_reload!(current.notifications, new_config.notifications, "notifications");
        check_reload!(current.safety, new_config.safety, "safety");
        check_reload!(current.jito.base_tip_lamports, new_config.jito.base_tip_lamports, "jito.base_tip_lamports");
        check_reload!(current.jito.dynamic_multiplier, new_config.jito.dynamic_multiplier, "jito.dynamic_multiplier");
        check_reload!(current.jito.emergency_multiplier, new_config.jito.emergency_multiplier, "jito.emergency_multiplier");
        check_reload!(current.priority_fee, new_config.priority_fee, "priority_fee");
        check_reload!(current.session, new_config.session, "session");

        // NOT hot-reloadable: bot.mode, rpc endpoints, wallet paths — require restart

        Ok(changed)
    }

    pub fn config_arc(&self) -> Arc<RwLock<AppConfig>> {
        Arc::clone(&self.config)
    }
}

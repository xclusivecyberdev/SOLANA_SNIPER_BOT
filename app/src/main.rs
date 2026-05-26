use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, broadcast};
use anyhow::{anyhow, Result};
use solana_sdk::signature::Keypair;

use core_config::{load_config, HotReloadWatcher, AppConfig};
use core_crypto::{BotKeypair, decrypt_keypair, prompt_passphrase, read_passphrase_file};
use core_storage::Storage;
use core_pricing::PriceFeed;
use core_telemetry::{init_tracing, LogBroadcast};
use chain_solana::{RpcPool, YellowstoneClient};
use safety::SafetyChecker;
use execution::Executor;
use threat_engine::ThreatAlertSender;
use interfaces::{HttpServer, TelegramBot};
use interfaces::http_ws::AppState;
use ops::{sweeper::Sweeper, watchdog::HeartbeatWriter};
use strategies::StrategyContext;
use core_types::ChainEvent;

const CONFIG_PATH: &str = "config.toml";
const DB_PATH: &str = "data/sniper.db";
const HEARTBEAT_PATH: &str = "data/heartbeat";
const WEB_DIST_PATH: &str = "web/dist";

#[tokio::main]
async fn main() -> Result<()> {
    // Load config
    let config = load_config(CONFIG_PATH)?;
    init_tracing(&config.bot.log_level);

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        mode = ?config.bot.mode,
        "Sniper Bot starting"
    );

    // Print security warning
    if matches!(config.bot.mode, core_types::BotMode::Live) {
        tracing::warn!("🔴 LIVE MODE ACTIVE — real capital at risk");
    }

    // Unlock bot wallet
    let keypair = unlock_wallet(&config).await?;
    let keypair_arc = Arc::new(keypair);
    let wallet_pubkey = keypair_arc.pubkey().to_string();
    tracing::info!(wallet = %wallet_pubkey, "Bot wallet unlocked");

    // Open storage
    let storage = Storage::open(DB_PATH).await?;
    storage.ruggers.warm_cache().await?;

    // Seed known ruggers if file exists
    if std::path::Path::new("data/known_ruggers.json").exists() {
        let json = tokio::fs::read_to_string("data/known_ruggers.json").await?;
        storage.ruggers.seed_from_json(&json).await?;
    }

    // Price feed
    let price = PriceFeed::new();
    price.update().await.ok(); // Initial fetch
    let price_clone = price.clone();
    tokio::spawn(async move { price_clone.spawn_updater().await; });

    // Log broadcast
    let log = LogBroadcast::new(1024);

    // Hot-reload config watcher
    let hot_reload = HotReloadWatcher::new(CONFIG_PATH.to_string(), config.clone());
    let config_arc = hot_reload.config_arc();

    // RPC pool
    let rpc_pool = Arc::new(RpcPool::new(
        config.rpc.providers.clone(),
        config.rpc.max_consecutive_errors,
        config.rpc.cooldown_secs,
    ));

    // Yellowstone gRPC client
    let yellowstone = Arc::new(YellowstoneClient::new(&config.rpc));

    // Threat alert channel
    let threat_tx = ThreatAlertSender::new(512);

    // Safety checker
    let safety = Arc::new(SafetyChecker::new(
        Arc::clone(&config_arc),
        storage.clone(),
        price.clone(),
    ));

    // Executor
    let rpc = rpc_pool.current_client()?;
    let executor = Arc::new(Executor::new(
        Arc::clone(&config_arc),
        Arc::clone(&keypair_arc),
        Arc::clone(&rpc_pool),
        price.clone(),
        storage.clone(),
        log.clone(),
    ));

    // Event routing: Yellowstone → strategy fanout channels
    let (event_tx, event_rx) = mpsc::channel::<ChainEvent>(4096);

    // Strategy context
    let (position_event_tx, _position_event_rx) = mpsc::channel(1024);
    let strategy_ctx = StrategyContext {
        config: Arc::clone(&config_arc),
        price: price.clone(),
        storage: storage.clone(),
        log: log.clone(),
        executor: Arc::clone(&executor),
        safety: Arc::clone(&safety),
        threat_alert_tx: threat_tx.clone(),
        position_event_tx,
    };

    // Spawn chain event fanout
    let watched_wallets = Arc::new(tokio::sync::RwLock::new(
        storage.wallets.get_all_addresses().await.unwrap_or_default()
    ));
    let open_pools = Arc::new(tokio::sync::RwLock::new(Vec::<String>::new()));

    // Spawn Yellowstone stream
    {
        let ys = Arc::clone(&yellowstone);
        let etx = event_tx.clone();
        let ww = Arc::clone(&watched_wallets);
        let op = Arc::clone(&open_pools);
        tokio::spawn(async move {
            ys.stream(etx, ww, op).await;
        });
    }

    // Spawn strategy event routers
    spawn_strategy_routers(event_rx, strategy_ctx.clone()).await;

    // Heartbeat writer
    let hb = HeartbeatWriter::new(HEARTBEAT_PATH, config.bot.heartbeat_interval_secs);
    tokio::spawn(async move { hb.run().await; });

    // Dead-token sweeper
    {
        let sweeper = Sweeper::new(
            rpc_pool.current_client()?,
            Arc::clone(&keypair_arc),
            storage.clone(),
            price.clone(),
        );
        tokio::spawn(async move { sweeper.run().await; });
    }

    // Write initial kill-switch state
    storage.state.set_kill_switch(false).await?;
    storage.state.set("paused", "false").await?;

    // HTTP server
    let app_state = AppState {
        config: Arc::clone(&config_arc),
        storage: storage.clone(),
        price: price.clone(),
        log_broadcast: log.clone(),
        threat_tx: threat_tx.clone(),
        bot_wallet_pubkey: wallet_pubkey.clone(),
    };

    let http_bind = "0.0.0.0:8080".to_string();
    let http_server = HttpServer::new(app_state, http_bind.clone(), WEB_DIST_PATH);
    tokio::spawn(async move {
        if let Err(e) = http_server.run().await {
            tracing::error!("HTTP server error: {e}");
        }
    });
    tracing::info!(bind = %http_bind, "Web UI available at http://localhost:8080");

    // Telegram bot (if configured)
    if config.telegram.enabled && !config.telegram.bot_token.is_empty() {
        let tg = TelegramBot::new(
            &config.telegram.bot_token,
            Arc::clone(&config_arc),
            storage.clone(),
            price.clone(),
            log.clone(),
        );
        tokio::spawn(async move { tg.run().await; });
        tracing::info!("Telegram bot started");
    }

    log.routine(format!("Sniper Bot v{} started in {:?} mode — wallet {}",
        env!("CARGO_PKG_VERSION"), config.bot.mode, &wallet_pubkey[..8]));

    // Keep alive
    tokio::signal::ctrl_c().await?;
    tracing::info!("Shutting down...");
    Ok(())
}

/// Spawn per-strategy tokio tasks with individual mpsc channels for events
async fn spawn_strategy_routers(
    mut event_rx: mpsc::Receiver<ChainEvent>,
    ctx: StrategyContext,
) {
    // Create per-strategy sender channels
    let (pump_launch_tx, pump_launch_rx) = mpsc::channel::<ChainEvent>(512);
    let (pump_migration_tx, pump_migration_rx) = mpsc::channel::<ChainEvent>(512);
    let (pump_late_tx, pump_late_rx) = mpsc::channel::<ChainEvent>(512);
    let (letsbonk_tx, letsbonk_rx) = mpsc::channel::<ChainEvent>(512);
    let (raydium_tx, raydium_rx) = mpsc::channel::<ChainEvent>(512);
    let (wallet_copy_tx, wallet_copy_rx) = mpsc::channel::<ChainEvent>(512);
    let (conviction_tx, conviction_rx) = mpsc::channel::<ChainEvent>(512);

    // Fanout task
    tokio::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            match &event {
                ChainEvent::TokenLaunch(e) if e.program == core_types::Program::PumpFun => {
                    let _ = pump_launch_tx.try_send(event.clone());
                }
                ChainEvent::TokenLaunch(e) if e.program == core_types::Program::LetsBonk => {
                    let _ = letsbonk_tx.try_send(event.clone());
                }
                ChainEvent::Migration(_) => {
                    let _ = pump_migration_tx.try_send(event.clone());
                }
                ChainEvent::Swap(s) if s.bonding_curve_pct.is_some() => {
                    let _ = pump_late_tx.try_send(event.clone());
                }
                ChainEvent::RaydiumPool(_) => {
                    let _ = raydium_tx.try_send(event.clone());
                }
                ChainEvent::WalletSwap(_) => {
                    let _ = wallet_copy_tx.try_send(event.clone());
                    let _ = conviction_tx.try_send(event.clone());
                }
                _ => {}
            }
        }
    });

    // Spawn strategy tasks
    let ctx1 = ctx.clone(); tokio::spawn(async move { strategies::pump_launch::run(ctx1, pump_launch_rx).await; });
    let ctx2 = ctx.clone(); tokio::spawn(async move { strategies::pump_migration::run(ctx2, pump_migration_rx).await; });
    let ctx3 = ctx.clone(); tokio::spawn(async move { strategies::pump_late_curve::run(ctx3, pump_late_rx).await; });
    let ctx4 = ctx.clone(); tokio::spawn(async move { strategies::letsbonk_launch::run(ctx4, letsbonk_rx).await; });
    let ctx5 = ctx.clone(); tokio::spawn(async move { strategies::raydium_new_pool::run(ctx5, raydium_rx).await; });
    let ctx6 = ctx.clone(); tokio::spawn(async move { strategies::wallet_copy::run(ctx6, wallet_copy_rx).await; });
    let ctx7 = ctx.clone(); tokio::spawn(async move { strategies::conviction::run(ctx7, conviction_rx).await; });
}

/// Unlock the bot wallet from the encrypted file
async fn unlock_wallet(config: &AppConfig) -> Result<Keypair> {
    let key_path = &config.wallet.encrypted_key_path;

    if !std::path::Path::new(key_path).exists() {
        // First-run: generate a new keypair and encrypt it
        tracing::info!("No wallet found at {key_path} — generating new keypair");
        let new_kp = BotKeypair::generate()?;
        let pubkey = new_kp.pubkey_base58();
        let mnemonic = new_kp.to_mnemonic()?;

        println!("\n╔══════════════════════════════════════════════════════╗");
        println!("║           NEW BOT WALLET GENERATED                   ║");
        println!("╠══════════════════════════════════════════════════════╣");
        println!("║ Public address: {pubkey}");
        println!("║ Mnemonic: {}", *mnemonic);
        println!("║                                                       ║");
        println!("║ ⚠ SAVE THIS MNEMONIC IN YOUR PASSWORD MANAGER NOW    ║");
        println!("║ Send SOL to this address to fund trading.             ║");
        println!("╚══════════════════════════════════════════════════════╝\n");

        let passphrase = prompt_passphrase("Set wallet passphrase: ").await?;
        let confirm = prompt_passphrase("Confirm passphrase: ").await?;
        if *passphrase != *confirm {
            return Err(anyhow!("Passphrases don't match"));
        }

        let encrypted = core_crypto::encrypt_keypair(new_kp.secret_bytes(), &passphrase)?;
        let json = serde_json::to_string_pretty(&encrypted)?;
        if let Some(parent) = std::path::Path::new(key_path).parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(key_path, &json).await?;
        tracing::info!("Wallet encrypted and saved to {key_path}");

        return Ok(new_kp.keypair().insecure_clone());
    }

    // Load and decrypt existing wallet
    let json = tokio::fs::read_to_string(key_path).await
        .map_err(|e| anyhow!("Cannot read wallet file: {e}"))?;
    let encrypted: core_crypto::EncryptedWallet = serde_json::from_str(&json)?;

    let passphrase = if let Some(pf) = &config.wallet.passphrase_file {
        read_passphrase_file(std::path::Path::new(pf)).await?
    } else {
        prompt_passphrase("Enter wallet passphrase: ").await?
    };

    let keypair_bytes = decrypt_keypair(&encrypted, &passphrase)?;
    let keypair = Keypair::from_bytes(&*keypair_bytes)
        .map_err(|e| anyhow!("Invalid keypair bytes: {e}"))?;

    Ok(keypair)
}

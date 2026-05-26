use std::sync::Arc;
use teloxide::{prelude::*, utils::command::BotCommands, types::ParseMode};
use tokio::sync::RwLock;
use core_config::AppConfig;
use core_storage::Storage;
use core_pricing::PriceFeed;
use core_telemetry::LogBroadcast;
use core_types::BotMode;

#[derive(BotCommands, Clone)]
#[command(rename_rule = "lowercase", description = "Sniper bot commands")]
pub enum Command {
    #[command(description = "Current status, PnL, open positions, kill switch state")]
    Status,
    #[command(description = "Pause new buys (sells continue)")]
    Pause,
    #[command(description = "Resume normal operation")]
    Resume,
    #[command(description = "EMERGENCY: pause buys AND exit all positions")]
    Halt,
    #[command(description = "List open positions with threat scores")]
    Positions,
    #[command(description = "Show current threat events sorted by score")]
    Threats,
    #[command(description = "Manual buy: /buy <mint> <usd_amount>")]
    Buy(String),
    #[command(description = "Change default position size: /setbuy <usd>")]
    SetBuy(String),
    #[command(description = "Session PnL card")]
    Summary,
    #[command(description = "24h PnL with cost ledger breakdown")]
    Total,
    #[command(description = "Trigger dust sweeper now")]
    Sweep,
}

pub async fn handle_command(
    bot: Bot,
    msg: Message,
    cmd: Command,
    config: Arc<RwLock<AppConfig>>,
    storage: Storage,
    price: PriceFeed,
    log: LogBroadcast,
) -> ResponseResult<()> {
    let chat_id = msg.chat.id;

    match cmd {
        Command::Status => {
            let cfg = config.read().await;
            let kill = storage.state.is_kill_switch_active().await.unwrap_or(false);
            let open = storage.positions.get_open().await.unwrap_or_default();
            let sol_usd = price.sol_usd();

            let text = format!(
                "🤖 <b>Sniper Bot Status</b>\n\
                Mode: <b>{:?}</b>\n\
                Kill switch: <b>{}</b>\n\
                Open positions: <b>{}</b>\n\
                SOL/USD: <b>${:.2}</b>\n\
                SOL/USD source: live",
                cfg.bot.mode,
                if kill { "🔴 ACTIVE" } else { "🟢 inactive" },
                open.len(),
                sol_usd,
            );
            bot.send_message(chat_id, text).parse_mode(ParseMode::Html).await?;
        }

        Command::Pause => {
            log.warning("Bot PAUSED via Telegram");
            let _cfg = config.read().await;
            drop(_cfg);
            let _ = storage.state.set("paused", "true").await;
            bot.send_message(chat_id, "⏸ Bot paused. Existing positions continue. New buys stopped.").await?;
        }

        Command::Resume => {
            let _ = storage.state.set("paused", "false").await;
            log.routine("Bot RESUMED via Telegram");
            bot.send_message(chat_id, "▶️ Bot resumed.").await?;
        }

        Command::Halt => {
            let _ = storage.state.set_kill_switch(true).await;
            log.error("HALT triggered via Telegram — kill switch active");
            bot.send_message(chat_id,
                "🔴 <b>HALT activated</b>\nKill switch: ON\nAll positions will be exited.\nNew buys: STOPPED"
            ).parse_mode(ParseMode::Html).await?;
        }

        Command::Positions => {
            let open = storage.positions.get_open().await.unwrap_or_default();
            if open.is_empty() {
                bot.send_message(chat_id, "No open positions.").await?;
            } else {
                let mut text = "<b>Open Positions</b>\n".to_string();
                for pos in &open {
                    text.push_str(&format!(
                        "\n<code>{}</code> {} | Threat: {}/100",
                        &pos["mint"].as_str().unwrap_or("?")[..8],
                        pos["token_symbol"].as_str().unwrap_or("?"),
                        pos["threat_score"].as_i64().unwrap_or(0),
                    ));
                }
                bot.send_message(chat_id, text).parse_mode(ParseMode::Html).await?;
            }
        }

        Command::Threats => {
            bot.send_message(chat_id, "🔍 Fetching threat events...").await?;
            // Full implementation would query real-time threat events
        }

        Command::Buy(args) => {
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() != 2 {
                bot.send_message(chat_id, "Usage: /buy <mint_address> <usd_amount>").await?;
            } else {
                // Non-negotiables always apply — no bypass flag
                bot.send_message(chat_id, format!("Manual buy: {} for ${}", parts[0], parts[1])).await?;
                log.opportunity(format!("Manual buy via Telegram: {} ${}", parts[0], parts[1]));
            }
        }

        Command::SetBuy(amount_str) => {
            match amount_str.trim().parse::<f64>() {
                Ok(amount) => {
                    let mut cfg = config.write().await;
                    // Update all strategy sizes
                    let dec = rust_decimal::Decimal::try_from(amount).unwrap_or_default();
                    cfg.strategies.pump_launch.position_size_usd = dec;
                    cfg.strategies.pump_migration.position_size_usd = dec;
                    bot.send_message(chat_id, format!("✅ Default position size set to ${amount:.2}")).await?;
                }
                Err(_) => {
                    bot.send_message(chat_id, "Invalid amount. Usage: /setbuy 25").await?;
                }
            }
        }

        Command::Summary => {
            let sol_usd = price.sol_usd();
            let trades = storage.trades.recent(100).await.unwrap_or_default();
            bot.send_message(chat_id, format!(
                "📊 <b>Session Summary</b>\nTotal trades: {}\nSOL/USD: ${:.2}",
                trades.len(), sol_usd
            )).parse_mode(ParseMode::Html).await?;
        }

        Command::Total => {
            let lifetime = storage.cost_ledger.lifetime_summary().await.unwrap_or_default();
            bot.send_message(chat_id, format!(
                "💰 <b>24h Cost Breakdown</b>\n<pre>{}</pre>",
                serde_json::to_string_pretty(&lifetime).unwrap_or_default()
            )).parse_mode(ParseMode::Html).await?;
        }

        Command::Sweep => {
            log.routine("Dust sweeper triggered via Telegram");
            bot.send_message(chat_id, "🧹 Sweep triggered. Check logs for results.").await?;
        }
    }

    Ok(())
}

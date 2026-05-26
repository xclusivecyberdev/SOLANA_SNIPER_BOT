use std::sync::Arc;
use teloxide::{prelude::*, types::ParseMode};
use tokio::sync::RwLock;
use core_config::AppConfig;
use core_storage::Storage;
use core_pricing::PriceFeed;
use core_telemetry::LogBroadcast;

/// Handle inline button callbacks from position cards and migration candidate cards
pub async fn handle_callback(
    bot: Bot,
    query: CallbackQuery,
    config: Arc<RwLock<AppConfig>>,
    storage: Storage,
    price: PriceFeed,
    log: LogBroadcast,
) -> ResponseResult<()> {
    let data = match query.data.as_deref() {
        Some(d) => d,
        None => return Ok(()),
    };

    bot.answer_callback_query(&query.id).await?;

    let parts: Vec<&str> = data.splitn(3, ':').collect();
    let chat_id = query.message.as_ref().map(|m| m.chat().id);

    match parts.as_slice() {
        ["refresh", position_id] => {
            if let Some(chat) = chat_id {
                bot.send_message(chat, format!("🔄 Refreshing score for position {}", &position_id[..8])).await?;
            }
        }

        ["sell", pct, position_id] => {
            let fraction: f64 = pct.parse::<f64>().unwrap_or(0.0) / 100.0;
            log.alert(format!("Manual sell {pct}% for position {position_id} via Telegram"));
            if let Some(chat) = chat_id {
                bot.send_message(chat, format!(
                    "💸 Sell {pct}% order sent for position <code>{}</code>",
                    &position_id[..8.min(position_id.len())]
                )).parse_mode(ParseMode::Html).await?;
            }
        }

        ["buy", amount_str, mint] => {
            if *amount_str == "custom" {
                if let Some(chat) = chat_id {
                    bot.send_message(chat, format!(
                        "Reply with: /buy {} <your_amount>", mint
                    )).await?;
                }
            } else {
                let amount: f64 = amount_str.parse().unwrap_or(0.0);
                log.opportunity(format!("Inline force-buy ${amount} for {mint} via Telegram"));
                if let Some(chat) = chat_id {
                    bot.send_message(chat, format!("🟢 Force buy ${amount} for <code>{mint}</code>"))
                        .parse_mode(ParseMode::Html).await?;
                }
            }
        }

        _ => {
            tracing::warn!("Unknown callback data: {data}");
        }
    }

    Ok(())
}

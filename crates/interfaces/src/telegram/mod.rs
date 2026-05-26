use std::sync::Arc;
use tokio::sync::RwLock;
use teloxide::{
    prelude::*,
    types::{ChatId, InlineKeyboardButton, InlineKeyboardMarkup, ParseMode},
    utils::command::BotCommands,
};
use anyhow::Result;

use core_config::AppConfig;
use core_storage::Storage;
use core_pricing::PriceFeed;
use core_telemetry::LogBroadcast;
use core_types::ThreatEvent;

mod commands;
mod callbacks;
mod cards;

pub use cards::TradeCard;

/// Telegram bot controller — full mobile control surface
pub struct TelegramBot {
    bot: Bot,
    config: Arc<RwLock<AppConfig>>,
    storage: Storage,
    price: PriceFeed,
    log: LogBroadcast,
}

impl TelegramBot {
    pub fn new(
        token: &str,
        config: Arc<RwLock<AppConfig>>,
        storage: Storage,
        price: PriceFeed,
        log: LogBroadcast,
    ) -> Self {
        Self {
            bot: Bot::new(token),
            config,
            storage,
            price,
            log,
        }
    }

    /// Start the Telegram bot polling loop
    pub async fn run(self) {
        let bot = self.bot.clone();
        let cfg = Arc::clone(&self.config);
        let storage = self.storage.clone();
        let price = self.price.clone();
        let log = self.log.clone();

        // Auth filter shared across all branches
        let auth_cfg = Arc::clone(&cfg);
        let auth_filter = move |msg: Message, config: Arc<RwLock<AppConfig>>| {
            let cfg = Arc::clone(&config);
            async move {
                let allowed_id = cfg.read().await.telegram.chat_id;
                allowed_id != 0 && msg.chat.id == ChatId(allowed_id)
            }
        };

        let command_handler = Update::filter_message()
            .filter_async(auth_filter)
            .filter_command::<commands::Command>()
            .endpoint(commands::handle_command);

        let callback_handler = Update::filter_callback_query()
            .endpoint(callbacks::handle_callback);

        let dispatch = Dispatcher::builder(
            bot,
            dptree::entry()
                .branch(command_handler)
                .branch(callback_handler),
        )
        .dependencies(dptree::deps![
            Arc::clone(&auth_cfg),
            storage.clone(),
            price.clone(),
            log.clone(),
        ])
        .enable_ctrlc_handler()
        .build();

        tracing::info!("Telegram bot started");
        dispatch.dispatch().await;
    }

    /// Send a trade card (buy or sell notification) to the operator
    pub async fn send_trade_card(&self, card: TradeCard) -> Result<()> {
        let cfg = self.config.read().await;
        if !cfg.telegram.enabled || cfg.telegram.chat_id == 0 { return Ok(()); }
        let chat_id = ChatId(cfg.telegram.chat_id);
        drop(cfg);

        let text = cards::format_trade_card(&card);
        let keyboard = if card.is_open {
            Some(position_keyboard(&card.position_id))
        } else {
            None
        };

        let mut req = self.bot.send_message(chat_id, text)
            .parse_mode(ParseMode::Html);
        if let Some(kb) = keyboard {
            req = req.reply_markup(kb);
        }
        req.await?;
        Ok(())
    }

    /// Send a threat alert
    pub async fn send_threat_alert(&self, event: &ThreatEvent) -> Result<()> {
        let cfg = self.config.read().await;
        if !cfg.telegram.enabled { return Ok(()); }
        let threshold = cfg.notifications.on_threat_score_above;
        if event.score.total < threshold { return Ok(()); }
        let chat_id = ChatId(cfg.telegram.chat_id);
        drop(cfg);

        let text = format!(
            "🔴 <b>THREAT ALERT</b>\nMint: <code>{}</code>\nScore: <b>{}/100</b> — {:?}\nSignal: {}\nAction: {:?}",
            event.mint,
            event.score.total,
            event.score.level,
            event.triggering_signal.description,
            event.score.recommended_action,
        );

        let keyboard = position_keyboard(&event.position_id.to_string());
        self.bot.send_message(chat_id, text)
            .parse_mode(ParseMode::Html)
            .reply_markup(keyboard)
            .await?;
        Ok(())
    }
}

fn position_keyboard(position_id: &str) -> InlineKeyboardMarkup {
    let id = position_id;
    InlineKeyboardMarkup::new(vec![
        vec![
            InlineKeyboardButton::callback("🔄 Refresh score", format!("refresh:{id}")),
        ],
        vec![
            InlineKeyboardButton::callback("💰 Sell 25%", format!("sell:25:{id}")),
            InlineKeyboardButton::callback("💰 Sell 50%", format!("sell:50:{id}")),
        ],
        vec![
            InlineKeyboardButton::callback("🔴 Sell 75%", format!("sell:75:{id}")),
            InlineKeyboardButton::callback("🔴 Sell 100%", format!("sell:100:{id}")),
        ],
    ])
}

pub fn migration_candidate_keyboard(mint: &str) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![
            InlineKeyboardButton::callback("🟢 Force Buy $10", format!("buy:10:{mint}")),
            InlineKeyboardButton::callback("🟢 Force Buy $25", format!("buy:25:{mint}")),
        ],
        vec![
            InlineKeyboardButton::callback("🟢 Force Buy $50", format!("buy:50:{mint}")),
            InlineKeyboardButton::callback("✏️ Custom amount", format!("buy:custom:{mint}")),
        ],
    ])
}

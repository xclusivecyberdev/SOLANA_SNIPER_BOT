/// Shadow mode: real transactions at 0.0001 SOL (100_000 lamports)
/// Validates the full pipeline — safety, sizing, tx build, submission, confirmation —
/// without risking meaningful capital.
///
/// Enabled by setting `bot.mode = "shadow"` in config.toml.
/// The Executor automatically uses 100_000 lamports instead of the configured position size.

pub const SHADOW_AMOUNT_LAMPORTS: u64 = 100_000; // 0.0001 SOL

pub fn is_shadow_mode(mode: &core_types::BotMode) -> bool {
    matches!(mode, core_types::BotMode::Shadow)
}

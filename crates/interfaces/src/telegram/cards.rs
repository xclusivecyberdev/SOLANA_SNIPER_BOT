use rust_decimal::Decimal;
use chrono::DateTime;
use core_types::ExitReason;

pub struct TradeCard {
    pub position_id: String,
    pub mint: String,
    pub token_name: Option<String>,
    pub token_symbol: Option<String>,
    pub is_open: bool,
    pub entry_price_sol: Decimal,
    pub current_price_sol: Option<Decimal>,
    pub sol_invested: u64,
    pub hold_time_secs: Option<i64>,
    pub pnl_sol: Option<Decimal>,
    pub pnl_usd: Option<Decimal>,
    pub pnl_pct: Option<Decimal>,
    pub priority_fee_lamports: u64,
    pub jito_tip_lamports: u64,
    pub slippage_bps: i64,
    pub exit_reason: Option<ExitReason>,
    pub threat_score: u8,
    pub latency_event_to_exec_ms: Option<u64>,
    pub latency_confirm_ms: Option<u64>,
}

pub fn format_trade_card(card: &TradeCard) -> String {
    let symbol = card.token_symbol.as_deref().unwrap_or("?");
    let name = card.token_name.as_deref().unwrap_or(symbol);

    if card.is_open {
        format!(
            "🟢 <b>BUY</b> {name} ({symbol})\n\
            Mint: <code>{}</code>\n\
            Entry: {:.6} SOL\n\
            Invested: {:.4} SOL\n\
            Threat: {}/100\n\
            Sig ID: <code>{}</code>",
            &card.mint[..8.min(card.mint.len())],
            card.entry_price_sol,
            card.sol_invested as f64 / 1e9,
            card.threat_score,
            &card.position_id[..8],
        )
    } else {
        let pnl_pct = card.pnl_pct.unwrap_or_default();
        let pnl_sol = card.pnl_sol.unwrap_or_default();
        let hold = card.hold_time_secs.unwrap_or(0);
        let emoji = if pnl_sol >= Decimal::ZERO { "💚" } else { "🔴" };
        let fees_lamports = card.priority_fee_lamports + card.jito_tip_lamports;

        format!(
            "{emoji} <b>SELL</b> {name} ({symbol})\n\
            PnL: <b>{:+.4} SOL ({:+.1}%)</b>\n\
            Fees: {:.5} SOL (priority+jito)\n\
            Slippage: {} bps\n\
            Hold: {}m {}s\n\
            Exit: {:?}\n\
            Threat@exit: {}/100\n\
            Latency: {}ms exec / {}ms confirm",
            pnl_sol, pnl_pct,
            fees_lamports as f64 / 1e9,
            card.slippage_bps,
            hold / 60, hold % 60,
            card.exit_reason.as_ref().map(|r| format!("{r:?}")).unwrap_or_default(),
            card.threat_score,
            card.latency_event_to_exec_ms.unwrap_or(0),
            card.latency_confirm_ms.unwrap_or(0),
        )
    }
}

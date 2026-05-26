use rust_decimal::Decimal;
use core_pricing::PriceFeed;
use core_config::schema::SafetyConfig;

/// Compute final position size in lamports, respecting price impact cap
pub fn compute_position_lamports(
    target_usd: Decimal,
    lp_sol_lamports: u64,
    price: &PriceFeed,
    safety: &SafetyConfig,
) -> Option<u64> {
    let target_lamports = price.usd_to_lamports(target_usd);
    let min_lamports = price.usd_to_lamports(safety.min_position_usd);

    if lp_sol_lamports == 0 {
        // No pool data yet — use target amount, rely on slippage min-out
        return Some(target_lamports);
    }

    let lp_sol = lp_sol_lamports as f64 / 1e9;
    let target_sol = target_lamports as f64 / 1e9;
    let max_impact = safety.max_price_impact_pct
        .to_string().parse::<f64>().unwrap_or(3.0);

    // price impact estimate using constant product AMM formula
    let impact_pct = target_sol / (lp_sol + target_sol) * 100.0;

    if impact_pct <= max_impact {
        return Some(target_lamports);
    }

    // Solve: max_impact/100 = adjusted / (lp + adjusted)
    // => adjusted = lp * max_impact / (100 - max_impact)
    let adjusted_sol = lp_sol * max_impact / (100.0 - max_impact);
    let adjusted_lamports = (adjusted_sol * 1e9) as u64;

    if adjusted_lamports < min_lamports {
        tracing::warn!(
            target_lamports,
            adjusted_lamports,
            min_lamports,
            "Position shrunk below minimum after impact cap — skipping"
        );
        return None;
    }

    tracing::info!(
        original_lamports = target_lamports,
        adjusted_lamports,
        impact_pct,
        max_impact,
        "Position size adjusted for price impact cap"
    );

    Some(adjusted_lamports)
}

/// Convert lamports to SOL
pub fn lamports_to_sol(lamports: u64) -> Decimal {
    Decimal::from(lamports) / Decimal::from(1_000_000_000u64)
}

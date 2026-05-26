use core_types::{ChainEvent, SwapEvent, Program};
use rust_decimal::Decimal;
use yellowstone_grpc_proto::prelude::SubscribeUpdateTransaction;
use super::common::*;
use crate::program_ids::PUMP_SWAP_PROGRAM;

/// Parse PumpSwap AMM transactions (post-migration swaps)
pub fn parse(
    tx: &SubscribeUpdateTransaction,
    account_keys: &[String],
    signature: &str,
    slot: u64,
) -> Option<Vec<ChainEvent>> {
    let program_id = PUMP_SWAP_PROGRAM.to_string();
    let instructions = find_instruction_data(tx, account_keys, &program_id);
    let mut events = Vec::new();

    for (data, accounts) in instructions {
        if data.len() < 8 { continue; }
        // PumpSwap buy/sell discriminators (to be updated with actual values)
        // For now use a generic swap detection
        if let Some(event) = parse_swap(data, account_keys, &accounts, signature, slot) {
            events.push(ChainEvent::Swap(event));
        }
    }

    if events.is_empty() { None } else { Some(events) }
}

fn parse_swap(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
) -> Option<SwapEvent> {
    if data.len() < 24 { return None; }

    // PumpSwap swap layout: [discriminator 8b][base_amount_in 8b][quote_amount_in 8b]
    let base_amount = read_u64_le(data, 8)?;
    let quote_amount = read_u64_le(data, 16)?;

    // Determine buy vs sell based on amount direction (simplified)
    let is_buy = base_amount > 0;

    let pool = accounts.get(0).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let mint = accounts.get(3).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let user = accounts.get(1).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    let (sol_amount, token_amount) = if is_buy {
        (quote_amount, base_amount)
    } else {
        (quote_amount, base_amount)
    };

    let price_sol = if token_amount > 0 {
        Decimal::from(sol_amount) / Decimal::from(token_amount)
    } else {
        Decimal::ZERO
    };

    Some(SwapEvent {
        signature: signature.to_string(),
        slot,
        timestamp: current_timestamp(),
        pool,
        mint,
        user,
        is_buy,
        sol_amount,
        token_amount,
        price_sol,
        program: Program::PumpSwap,
        new_virtual_sol_reserves: None,
        new_virtual_token_reserves: None,
        bonding_curve_pct: None,
    })
}

use core_types::{ChainEvent, TokenLaunchEvent, SwapEvent, Program};
use rust_decimal::Decimal;
use yellowstone_grpc_proto::prelude::SubscribeUpdateTransaction;
use super::common::*;
use crate::program_ids::LETSBONK_PROGRAM;

pub fn parse(
    tx: &SubscribeUpdateTransaction,
    account_keys: &[String],
    signature: &str,
    slot: u64,
) -> Option<Vec<ChainEvent>> {
    let program_id = LETSBONK_PROGRAM.to_string();
    let instructions = find_instruction_data(tx, account_keys, &program_id);
    let mut events = Vec::new();

    for (data, accounts) in instructions {
        if data.len() < 8 { continue; }
        let disc: [u8; 8] = data[..8].try_into().ok()?;

        // LetsBonk discriminators — update when ABI is confirmed
        // Using Anchor discriminator format: sha256("global:create")[..8]
        match disc {
            // Launch event
            [181, 157, 89, 67, 143, 182, 52, 72] => {
                if let Some(ev) = parse_launch(data, account_keys, &accounts, signature, slot) {
                    events.push(ChainEvent::TokenLaunch(ev));
                }
            }
            // Buy event
            [102, 6, 61, 18, 1, 218, 235, 234] => {
                if let Some(ev) = parse_swap(data, account_keys, &accounts, signature, slot, true) {
                    events.push(ChainEvent::Swap(ev));
                }
            }
            _ => {}
        }
    }

    if events.is_empty() { None } else { Some(events) }
}

fn parse_launch(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
) -> Option<TokenLaunchEvent> {
    let mint = accounts.get(0).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let deployer = accounts.get(1).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    Some(TokenLaunchEvent {
        signature: signature.to_string(),
        slot,
        timestamp: current_timestamp(),
        mint,
        deployer,
        bonding_curve: None,
        initial_virtual_sol_reserves: None,
        initial_virtual_token_reserves: None,
        program: Program::LetsBonk,
        name: None,
        symbol: None,
        uri: None,
    })
}

fn parse_swap(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
    is_buy: bool,
) -> Option<SwapEvent> {
    if data.len() < 24 { return None; }
    let token_amount = read_u64_le(data, 8)?;
    let sol_amount = read_u64_le(data, 16)?;

    let pool = accounts.get(0).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let mint = accounts.get(2).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let user = accounts.get(4).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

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
        program: Program::LetsBonk,
        new_virtual_sol_reserves: None,
        new_virtual_token_reserves: None,
        bonding_curve_pct: None,
    })
}

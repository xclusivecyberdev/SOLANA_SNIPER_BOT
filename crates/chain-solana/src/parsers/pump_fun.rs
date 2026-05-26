use core_types::{ChainEvent, TokenLaunchEvent, SwapEvent, MigrationEvent, Program};
use rust_decimal::Decimal;
use yellowstone_grpc_proto::prelude::SubscribeUpdateTransaction;
use super::common::*;
use crate::program_ids::*;

/// Parse Pump.fun transactions: Create, Buy, Sell, Migrate
pub fn parse(
    tx: &SubscribeUpdateTransaction,
    account_keys: &[String],
    signature: &str,
    slot: u64,
) -> Option<Vec<ChainEvent>> {
    let program_id = PUMP_FUN_PROGRAM.to_string();
    let instructions = find_instruction_data(tx, account_keys, &program_id);
    let mut events = Vec::new();

    for (data, accounts) in instructions {
        if data.len() < 8 { continue; }
        let disc: [u8; 8] = data[..8].try_into().ok()?;

        match disc {
            PUMP_FUN_CREATE_DISCRIMINATOR => {
                if let Some(event) = parse_create(data, account_keys, &accounts, signature, slot) {
                    events.push(ChainEvent::TokenLaunch(event));
                }
            }
            PUMP_FUN_BUY_DISCRIMINATOR => {
                if let Some(event) = parse_swap(data, account_keys, &accounts, signature, slot, true) {
                    events.push(ChainEvent::Swap(event));
                }
            }
            PUMP_FUN_SELL_DISCRIMINATOR => {
                if let Some(event) = parse_swap(data, account_keys, &accounts, signature, slot, false) {
                    events.push(ChainEvent::Swap(event));
                }
            }
            PUMP_FUN_MIGRATE_DISCRIMINATOR => {
                if let Some(event) = parse_migrate(data, account_keys, &accounts, signature, slot) {
                    events.push(ChainEvent::Migration(event));
                }
            }
            _ => {}
        }
    }

    if events.is_empty() { None } else { Some(events) }
}

fn parse_create(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
) -> Option<TokenLaunchEvent> {
    // Pump.fun Create instruction layout (after 8-byte discriminator):
    // name: String (4 + len bytes)
    // symbol: String (4 + len bytes)
    // uri: String (4 + len bytes)
    // Then accounts: [mint, bonding_curve, associated_bonding_curve, global, mpl_token, user, ...]
    let payload = &data[8..];

    let (name, offset) = read_string(payload, 0)?;
    let (symbol, offset) = read_string(payload, offset)?;
    let (uri, _) = read_string(payload, offset)?;

    let mint_addr = accounts.get(0).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let bonding_curve_addr = accounts.get(1).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s));
    let deployer = accounts.get(5).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    Some(TokenLaunchEvent {
        signature: signature.to_string(),
        slot,
        timestamp: current_timestamp(),
        mint: mint_addr,
        deployer,
        bonding_curve: bonding_curve_addr,
        initial_virtual_sol_reserves: None, // Read from account state if needed
        initial_virtual_token_reserves: None,
        program: Program::PumpFun,
        name: if name.is_empty() { None } else { Some(name) },
        symbol: if symbol.is_empty() { None } else { Some(symbol) },
        uri: if uri.is_empty() { None } else { Some(uri) },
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
    // Buy layout after discriminator:
    //   amount (u64) - token amount
    //   max_sol_cost (u64) - max SOL to spend (buy) or min_sol_output (sell)
    if data.len() < 24 { return None; }
    let token_amount = read_u64_le(data, 8)?;
    let sol_amount = read_u64_le(data, 16)?;

    // Accounts for buy: [global, fee_recipient, mint, bonding_curve, assoc_bonding_curve, assoc_user, user, ...]
    let mint = accounts.get(2).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let pool = accounts.get(3).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let user = accounts.get(6).and_then(|&i| account_keys.get(i))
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
        program: Program::PumpFun,
        new_virtual_sol_reserves: None,
        new_virtual_token_reserves: None,
        bonding_curve_pct: None,
    })
}

fn parse_migrate(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
) -> Option<MigrationEvent> {
    let mint = accounts.get(2).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let source_pool = accounts.get(3).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let deployer = accounts.get(0).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    Some(MigrationEvent {
        signature: signature.to_string(),
        slot,
        timestamp: current_timestamp(),
        mint,
        source_pool,
        dest_pool: None,
        deployer,
        liquidity_sol: 0,
        liquidity_token: 0,
        is_lp_burned: false,
        is_lp_locked: false,
    })
}

/// Read a borsh-encoded string (4-byte length prefix + UTF-8 bytes)
fn read_string(data: &[u8], offset: usize) -> Option<(String, usize)> {
    if data.len() < offset + 4 { return None; }
    let len = u32::from_le_bytes(data[offset..offset+4].try_into().ok()?) as usize;
    let end = offset + 4 + len;
    if data.len() < end { return None; }
    let s = std::str::from_utf8(&data[offset+4..end]).ok()?.to_string();
    Some((s, end))
}

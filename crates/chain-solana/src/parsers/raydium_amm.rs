use core_types::{ChainEvent, RaydiumPoolCreatedEvent, SwapEvent, Program};
use rust_decimal::Decimal;
use yellowstone_grpc_proto::prelude::SubscribeUpdateTransaction;
use super::common::*;
use crate::program_ids::RAYDIUM_AMM_PROGRAM;

/// Raydium AMM V4 initialize2 discriminator (instruction #1)
const INITIALIZE2_DISCRIMINATOR: u8 = 1;

pub fn parse(
    tx: &SubscribeUpdateTransaction,
    account_keys: &[String],
    signature: &str,
    slot: u64,
) -> Option<Vec<ChainEvent>> {
    let program_id = RAYDIUM_AMM_PROGRAM.to_string();
    let instructions = find_instruction_data(tx, account_keys, &program_id);
    let mut events = Vec::new();

    for (data, accounts) in instructions {
        if data.is_empty() { continue; }

        match data[0] {
            INITIALIZE2_DISCRIMINATOR => {
                if let Some(event) = parse_initialize2(data, account_keys, &accounts, signature, slot) {
                    events.push(ChainEvent::RaydiumPool(event));
                }
            }
            9 | 11 => {
                // Raydium swap instructions (swapBaseIn = 9, swapBaseOut = 11)
                if let Some(event) = parse_swap(data, account_keys, &accounts, signature, slot, data[0] == 9) {
                    events.push(ChainEvent::Swap(event));
                }
            }
            _ => {}
        }
    }

    if events.is_empty() { None } else { Some(events) }
}

fn parse_initialize2(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
) -> Option<RaydiumPoolCreatedEvent> {
    // initialize2: [discriminator][nonce u8][open_time i64][init_pc_amount u64][init_coin_amount u64]
    if data.len() < 26 { return None; }

    let init_pc_amount = read_u64_le(data, 10)?;
    let init_coin_amount = read_u64_le(data, 18)?;

    // Account layout for initialize2:
    // [0] token_program, [1] ata_program, [2] sysvar_rent, [3] amm,
    // [4] amm_authority, [5] amm_open_orders, [6] lp_mint, [7] coin_mint,
    // [8] pc_mint, [9] pool_coin_token_account, [10] pool_pc_token_account,
    // [11] pool_withdraw_queue, [12] amm_target_orders, [13] pool_temp_lp,
    // [14] serum_market, [15] user_wallet, ...
    let pool = accounts.get(3).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let mint_a = accounts.get(7).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let mint_b = accounts.get(8).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let deployer = accounts.get(15).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    Some(RaydiumPoolCreatedEvent {
        signature: signature.to_string(),
        slot,
        timestamp: current_timestamp(),
        pool,
        mint_a,
        mint_b,
        initial_liquidity_a: init_coin_amount,
        initial_liquidity_b: init_pc_amount,
        deployer,
    })
}

fn parse_swap(
    data: &[u8],
    account_keys: &[String],
    accounts: &[usize],
    signature: &str,
    slot: u64,
    is_base_in: bool,
) -> Option<SwapEvent> {
    if data.len() < 17 { return None; }

    // swapBaseIn: [disc][amount_in u64][minimum_amount_out u64]
    let amount_in = read_u64_le(data, 1)?;
    let _minimum_out = read_u64_le(data, 9)?;

    let pool = accounts.get(1).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;
    let user = accounts.last().and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    // For Raydium we need to check which mint is SOL (WSOL) to determine direction
    let mint = accounts.get(8).and_then(|&i| account_keys.get(i))
        .and_then(|s| parse_pubkey(s))?;

    Some(SwapEvent {
        signature: signature.to_string(),
        slot,
        timestamp: current_timestamp(),
        pool,
        mint,
        user,
        is_buy: is_base_in,
        sol_amount: amount_in,
        token_amount: 0, // resolved from transaction inner instructions
        price_sol: Decimal::ZERO,
        program: Program::Raydium,
        new_virtual_sol_reserves: None,
        new_virtual_token_reserves: None,
        bonding_curve_pct: None,
    })
}

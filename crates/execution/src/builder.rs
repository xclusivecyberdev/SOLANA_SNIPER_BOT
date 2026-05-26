use anyhow::{anyhow, Result};
use solana_sdk::{
    compute_budget::ComputeBudgetInstruction,
    instruction::Instruction,
    message::Message,
    pubkey::Pubkey,
    transaction::Transaction,
    hash::Hash,
};
use solana_client::nonblocking::rpc_client::RpcClient;
use core_types::Program;
use crate::jito_tip;
use core_config::schema::JitoConfig;

/// Build a swap transaction for the given program with priority fee + Jito tip
pub async fn build_swap_tx(
    rpc: &RpcClient,
    payer: &Pubkey,
    swap_ixs: Vec<Instruction>,
    priority_fee_microlamports: u64,
    jito_tip_lamports: u64,
    jito_config: &JitoConfig,
) -> Result<Transaction> {
    let recent_blockhash = rpc.get_latest_blockhash().await
        .map_err(|e| anyhow!("Failed to get blockhash: {e}"))?;

    let mut ixs = Vec::new();

    // Compute budget: set priority fee
    ixs.push(ComputeBudgetInstruction::set_compute_unit_price(priority_fee_microlamports));
    ixs.push(ComputeBudgetInstruction::set_compute_unit_limit(400_000));

    // Main swap instructions
    ixs.extend(swap_ixs);

    // Jito tip instruction (last)
    if jito_config.enabled && jito_tip_lamports > 0 {
        ixs.push(jito_tip::tip_instruction(payer, jito_tip_lamports));
    }

    let message = Message::new(&ixs, Some(payer));
    Ok(Transaction::new_unsigned(message))
}

/// Build Pump.fun buy instruction
pub fn pump_fun_buy_ix(
    payer: &Pubkey,
    mint: &Pubkey,
    bonding_curve: &Pubkey,
    associated_bonding_curve: &Pubkey,
    user_token_account: &Pubkey,
    sol_amount: u64,
    min_token_out: u64,
) -> Instruction {
    use solana_sdk::instruction::AccountMeta;
    use chain_solana::program_ids::*;

    // Pump.fun buy discriminator
    let mut data = PUMP_FUN_BUY_DISCRIMINATOR.to_vec();
    data.extend_from_slice(&min_token_out.to_le_bytes()); // amount (token out)
    data.extend_from_slice(&sol_amount.to_le_bytes());    // max_sol_cost

    let global = derive_pump_global();
    let fee_recipient = derive_pump_fee_recipient();

    Instruction {
        program_id: PUMP_FUN_PROGRAM,
        accounts: vec![
            AccountMeta::new_readonly(global, false),
            AccountMeta::new(fee_recipient, false),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(*bonding_curve, false),
            AccountMeta::new(*associated_bonding_curve, false),
            AccountMeta::new(*user_token_account, false),
            AccountMeta::new(*payer, true),
            AccountMeta::new_readonly(solana_sdk::system_program::id(), false),
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            AccountMeta::new_readonly(solana_sdk::sysvar::rent::id(), false),
            AccountMeta::new_readonly(PUMP_FUN_PROGRAM, false),
            AccountMeta::new_readonly(PUMP_FUN_PROGRAM, false),
        ],
        data,
    }
}

/// Build Pump.fun sell instruction
pub fn pump_fun_sell_ix(
    payer: &Pubkey,
    mint: &Pubkey,
    bonding_curve: &Pubkey,
    associated_bonding_curve: &Pubkey,
    user_token_account: &Pubkey,
    token_amount: u64,
    min_sol_out: u64,
) -> Instruction {
    use solana_sdk::instruction::AccountMeta;
    use chain_solana::program_ids::*;

    let mut data = PUMP_FUN_SELL_DISCRIMINATOR.to_vec();
    data.extend_from_slice(&token_amount.to_le_bytes());
    data.extend_from_slice(&min_sol_out.to_le_bytes());

    let global = derive_pump_global();
    let fee_recipient = derive_pump_fee_recipient();

    Instruction {
        program_id: PUMP_FUN_PROGRAM,
        accounts: vec![
            AccountMeta::new_readonly(global, false),
            AccountMeta::new(fee_recipient, false),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(*bonding_curve, false),
            AccountMeta::new(*associated_bonding_curve, false),
            AccountMeta::new(*user_token_account, false),
            AccountMeta::new(*payer, true),
            AccountMeta::new_readonly(solana_sdk::system_program::id(), false),
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            AccountMeta::new_readonly(PUMP_FUN_PROGRAM, false),
        ],
        data,
    }
}

fn derive_pump_global() -> Pubkey {
    Pubkey::find_program_address(
        &[b"global"],
        &chain_solana::program_ids::PUMP_FUN_PROGRAM,
    ).0
}

fn derive_pump_fee_recipient() -> Pubkey {
    // Pump.fun protocol fee recipient — fixed address
    "CebN5WGQ4jvEPvsVU4EoHEpgzq1VV7AbicfhtW4xC9iM"
        .parse()
        .unwrap()
}

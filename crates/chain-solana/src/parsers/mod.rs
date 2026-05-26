pub mod pump_fun;
pub mod pump_swap;
pub mod raydium_amm;
pub mod letsbonk;
pub mod common;

use core_types::ChainEvent;
use yellowstone_grpc_proto::prelude::SubscribeUpdateTransaction;

/// Top-level parser: routes a raw transaction to the appropriate sub-parser
pub fn parse_transaction(tx: &SubscribeUpdateTransaction) -> Option<Vec<ChainEvent>> {
    let info = tx.transaction.as_ref()?;
    let tx_data = info.transaction.as_ref()?;
    let message = tx_data.message.as_ref()?;

    // Extract account keys from the transaction message
    let account_keys: Vec<String> = message.account_keys.iter()
        .map(|k| bs58::encode(k).into_string())
        .collect();

    let signature = bs58::encode(info.signatures.first().unwrap_or(&vec![])).into_string();
    let slot = tx.slot;

    let mut events = Vec::new();

    // Route based on program presence in account keys
    let pump_fun_str = crate::program_ids::PUMP_FUN_PROGRAM.to_string();
    let raydium_str = crate::program_ids::RAYDIUM_AMM_PROGRAM.to_string();
    let letsbonk_str = crate::program_ids::LETSBONK_PROGRAM.to_string();
    let pump_swap_str = crate::program_ids::PUMP_SWAP_PROGRAM.to_string();

    if account_keys.contains(&pump_fun_str) {
        if let Some(ev) = pump_fun::parse(tx, &account_keys, &signature, slot) {
            events.extend(ev);
        }
    }
    if account_keys.contains(&pump_swap_str) {
        if let Some(ev) = pump_swap::parse(tx, &account_keys, &signature, slot) {
            events.extend(ev);
        }
    }
    if account_keys.contains(&raydium_str) {
        if let Some(ev) = raydium_amm::parse(tx, &account_keys, &signature, slot) {
            events.extend(ev);
        }
    }
    if account_keys.contains(&letsbonk_str) {
        if let Some(ev) = letsbonk::parse(tx, &account_keys, &signature, slot) {
            events.extend(ev);
        }
    }

    if events.is_empty() { None } else { Some(events) }
}

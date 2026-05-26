use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;
use anyhow::Result;
use yellowstone_grpc_proto::prelude::SubscribeUpdateTransaction;

/// Extract the instruction data for a given program in the transaction
pub fn find_instruction_data<'a>(
    tx: &'a SubscribeUpdateTransaction,
    account_keys: &[String],
    program_id: &str,
) -> Vec<(&'a [u8], Vec<usize>)> {
    let info = match tx.transaction.as_ref() { Some(i) => i, None => return vec![] };
    let tx_data = match info.transaction.as_ref() { Some(t) => t, None => return vec![] };
    let message = match tx_data.message.as_ref() { Some(m) => m, None => return vec![] };

    let program_idx = account_keys.iter().position(|k| k == program_id);
    let program_idx = match program_idx { Some(i) => i, None => return vec![] };

    let mut results = Vec::new();
    for ix in &message.instructions {
        if ix.program_id_index as usize == program_idx {
            let accounts: Vec<usize> = ix.accounts.iter().map(|&a| a as usize).collect();
            results.push((ix.data.as_slice(), accounts));
        }
    }
    results
}

pub fn parse_pubkey(b58: &str) -> Option<Pubkey> {
    Pubkey::from_str(b58).ok()
}

pub fn bytes_to_pubkey(bytes: &[u8]) -> Option<Pubkey> {
    if bytes.len() == 32 {
        Some(Pubkey::try_from(bytes).unwrap())
    } else {
        None
    }
}

pub fn read_u64_le(data: &[u8], offset: usize) -> Option<u64> {
    data.get(offset..offset + 8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
}

pub fn read_i64_le(data: &[u8], offset: usize) -> Option<i64> {
    data.get(offset..offset + 8)
        .map(|b| i64::from_le_bytes(b.try_into().unwrap()))
}

pub fn current_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

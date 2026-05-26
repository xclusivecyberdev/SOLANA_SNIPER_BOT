use anyhow::Result;
use std::sync::Arc;
use solana_sdk::{
    pubkey::Pubkey,
    signer::Signer,
    signature::Keypair,
    instruction::Instruction,
    transaction::Transaction,
    commitment_config::CommitmentConfig,
};
use solana_client::nonblocking::rpc_client::RpcClient;
use spl_token::instruction as token_ix;
use core_storage::Storage;
use core_pricing::PriceFeed;
use core_types::{CostLedgerEntry, CostCategory};
use chrono::Utc;

const TOKEN_PROGRAM_ID: Pubkey = spl_token::id();
const TOKEN_2022_PROGRAM_ID: Pubkey = solana_sdk::pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

/// Dead-token ATA sweeper: closes zero-balance token accounts to reclaim rent.
/// Runs every 30 minutes. Handles both SPL Token and Token-2022.
pub struct Sweeper {
    rpc: Arc<RpcClient>,
    keypair: Arc<Keypair>,
    storage: Storage,
    price: PriceFeed,
}

impl Sweeper {
    pub fn new(rpc: Arc<RpcClient>, keypair: Arc<Keypair>, storage: Storage, price: PriceFeed) -> Self {
        Self { rpc, keypair, storage, price }
    }

    pub async fn run(self) {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(30 * 60));
        loop {
            interval.tick().await;
            if let Err(e) = self.sweep().await {
                tracing::error!("Sweeper error: {e}");
            }
        }
    }

    async fn sweep(&self) -> Result<()> {
        let owner = self.keypair.pubkey();
        let mut total_reclaimed: u64 = 0;
        let mut accounts_closed = 0;

        // Get open position mints to avoid sweeping active positions
        let open_rows = self.storage.positions.get_open().await?;
        let active_mints: std::collections::HashSet<String> = open_rows.iter()
            .filter_map(|r| r["mint"].as_str().map(String::from))
            .collect();

        // Check both SPL Token and Token-2022 ATAs
        for program_id in &[TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
            let accounts = self.rpc
                .get_token_accounts_by_owner(
                    &owner,
                    solana_client::rpc_request::TokenAccountsFilter::ProgramId(*program_id),
                )
                .await?;

            for (addr, account) in &accounts {
                // Parse mint from account data
                if account.data.len() < 32 { continue; }
                let mint_bytes = &account.data[..32];
                let mint_str = bs58::encode(mint_bytes).into_string();

                // Skip active position mints
                if active_mints.contains(&mint_str) { continue; }

                // Check balance is zero
                let balance: u64 = match self.rpc
                    .get_token_account_balance(addr)
                    .await
                {
                    Ok(b) => b.amount.parse().unwrap_or(u64::MAX),
                    Err(_) => continue,
                };

                if balance > 0 { continue; }

                // Close the ATA
                match self.close_ata(addr, program_id).await {
                    Ok(rent_reclaimed) => {
                        total_reclaimed += rent_reclaimed;
                        accounts_closed += 1;
                        tracing::info!(
                            ata = %addr,
                            mint = %mint_str,
                            rent_lamports = rent_reclaimed,
                            "Swept dead ATA"
                        );

                        // Record in cost ledger
                        let _ = self.storage.cost_ledger.record(&CostLedgerEntry {
                            id: 0,
                            trade_id: None,
                            category: CostCategory::RentReclaimed,
                            amount_lamports: rent_reclaimed,
                            amount_usd: self.price.lamports_to_usd(rent_reclaimed),
                            timestamp: Utc::now(),
                        }).await;
                    }
                    Err(e) => {
                        tracing::warn!(ata = %addr, "Failed to close ATA: {e}");
                    }
                }
            }
        }

        if accounts_closed > 0 {
            tracing::info!(
                accounts = accounts_closed,
                reclaimed_sol = total_reclaimed as f64 / 1e9,
                "Sweep complete"
            );
        }

        Ok(())
    }

    async fn close_ata(
        &self,
        ata_pubkey: &Pubkey,
        token_program: &Pubkey,
    ) -> Result<u64> {
        let owner = self.keypair.pubkey();

        // Get rent before closing
        let account = self.rpc.get_account(ata_pubkey).await?;
        let lamports = account.lamports;

        let close_ix = token_ix::close_account(
            token_program,
            ata_pubkey,
            &owner, // destination
            &owner, // authority
            &[],
        )?;

        let recent_blockhash = self.rpc.get_latest_blockhash().await?;
        let mut tx = Transaction::new_with_payer(&[close_ix], Some(&owner));
        tx.sign(&[self.keypair.as_ref()], recent_blockhash);

        self.rpc
            .send_and_confirm_transaction_with_spinner_and_commitment(
                &tx,
                CommitmentConfig::confirmed(),
            )
            .await?;

        Ok(lamports)
    }
}

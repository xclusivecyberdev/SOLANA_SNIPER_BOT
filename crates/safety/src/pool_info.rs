use anyhow::Result;
use rust_decimal::Decimal;
use solana_sdk::pubkey::Pubkey;
use solana_client::nonblocking::rpc_client::RpcClient;

/// On-chain pool/token state fetched for safety checks
#[derive(Debug, Clone)]
pub struct PoolInfo {
    pub mint: Pubkey,
    pub pool: Pubkey,
    pub mint_authority: Option<Pubkey>,
    pub freeze_authority: Option<Pubkey>,
    pub lp_sol_reserves: u64,
    pub lp_token_reserves: u64,
    pub lp_is_burned: bool,
    pub lp_is_locked: bool,
    pub bonding_curve_pct: Option<Decimal>,
    pub top10_holder_pct: Decimal,
    pub deployer: Pubkey,
    pub deployer_sol_balance: u64,
    pub deployer_token_holdings_pct: Decimal,
    pub token_name: Option<String>,
    pub token_symbol: Option<String>,
    pub metadata_uri: Option<String>,
    pub unique_buyers_last_2min: u32,
    pub token_age_secs: u64,
}

impl PoolInfo {
    /// Fetch from chain. Returns None if the account cannot be found.
    pub async fn fetch(
        rpc: &RpcClient,
        mint: &Pubkey,
        pool: &Pubkey,
        deployer: &Pubkey,
    ) -> Result<Self> {
        // Fetch mint account to check mint/freeze authority
        let mint_account = rpc.get_account(mint).await?;
        let (mint_authority, freeze_authority) = parse_mint_authorities(&mint_account.data);

        // Fetch deployer SOL balance
        let deployer_sol = rpc.get_balance(deployer).await.unwrap_or(0);

        // For now, return a minimal PoolInfo.
        // Full implementation would fetch LP token accounts, holder distribution, etc.
        Ok(Self {
            mint: *mint,
            pool: *pool,
            mint_authority,
            freeze_authority,
            lp_sol_reserves: 0,
            lp_token_reserves: 0,
            lp_is_burned: false,
            lp_is_locked: false,
            bonding_curve_pct: None,
            top10_holder_pct: Decimal::ZERO,
            deployer: *deployer,
            deployer_sol_balance: deployer_sol,
            deployer_token_holdings_pct: Decimal::ZERO,
            token_name: None,
            token_symbol: None,
            metadata_uri: None,
            unique_buyers_last_2min: 0,
            token_age_secs: 0,
        })
    }
}

fn parse_mint_authorities(data: &[u8]) -> (Option<Pubkey>, Option<Pubkey>) {
    // SPL Token Mint layout:
    // [0..4] mint_authority_option (u32)
    // [4..36] mint_authority (Pubkey, valid if option == 1)
    // [36..44] supply (u64)
    // [44] decimals (u8)
    // [45] is_initialized (bool)
    // [46..50] freeze_authority_option (u32)
    // [50..82] freeze_authority (Pubkey, valid if option == 1)
    if data.len() < 82 { return (None, None); }

    let mint_authority = if u32::from_le_bytes(data[0..4].try_into().unwrap_or([0;4])) == 1 {
        Some(Pubkey::try_from(&data[4..36]).unwrap_or(Pubkey::default()))
    } else {
        None
    };

    let freeze_authority = if u32::from_le_bytes(data[46..50].try_into().unwrap_or([0;4])) == 1 {
        Some(Pubkey::try_from(&data[50..82]).unwrap_or(Pubkey::default()))
    } else {
        None
    };

    (mint_authority, freeze_authority)
}

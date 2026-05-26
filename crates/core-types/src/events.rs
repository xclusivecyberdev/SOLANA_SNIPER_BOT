use serde::{Deserialize, Serialize};
use rust_decimal::Decimal;
use chrono::{DateTime, Utc};
use solana_sdk::pubkey::Pubkey;

/// On-chain programs we monitor
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Program {
    PumpFun,
    PumpSwap,
    Raydium,
    LetsBonk,
    Unknown,
}

/// A new token was created on a monitored launchpad
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenLaunchEvent {
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub mint: Pubkey,
    pub deployer: Pubkey,
    pub bonding_curve: Option<Pubkey>,
    pub initial_virtual_sol_reserves: Option<u64>,
    pub initial_virtual_token_reserves: Option<u64>,
    pub program: Program,
    pub name: Option<String>,
    pub symbol: Option<String>,
    pub uri: Option<String>,
}

/// A swap occurred in a pool we monitor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapEvent {
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub pool: Pubkey,
    pub mint: Pubkey,
    pub user: Pubkey,
    pub is_buy: bool,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub price_sol: Decimal,
    pub program: Program,
    pub new_virtual_sol_reserves: Option<u64>,
    pub new_virtual_token_reserves: Option<u64>,
    pub bonding_curve_pct: Option<Decimal>,
}

/// A Pump.fun token migrated to PumpSwap/Raydium
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationEvent {
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub mint: Pubkey,
    pub source_pool: Pubkey,
    pub dest_pool: Option<Pubkey>,
    pub deployer: Pubkey,
    pub liquidity_sol: u64,
    pub liquidity_token: u64,
    pub is_lp_burned: bool,
    pub is_lp_locked: bool,
}

/// A new Raydium AMM pool was created
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaydiumPoolCreatedEvent {
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub pool: Pubkey,
    pub mint_a: Pubkey,
    pub mint_b: Pubkey,
    pub initial_liquidity_a: u64,
    pub initial_liquidity_b: u64,
    pub deployer: Pubkey,
}

/// A watched wallet performed a swap
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalletSwapEvent {
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub wallet: Pubkey,
    pub mint: Pubkey,
    pub pool: Pubkey,
    pub is_buy: bool,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub program: Program,
}

/// A liquidity change in a pool (LP add or remove)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiquidityChangeEvent {
    pub signature: String,
    pub slot: u64,
    pub timestamp: DateTime<Utc>,
    pub pool: Pubkey,
    pub mint: Pubkey,
    pub provider: Pubkey,
    pub sol_delta: i64,
    pub token_delta: i64,
    pub is_removal: bool,
    pub new_sol_reserves: u64,
    pub new_token_reserves: u64,
}

/// Top-level event enum consumed by the main event router
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChainEvent {
    TokenLaunch(TokenLaunchEvent),
    Swap(SwapEvent),
    Migration(MigrationEvent),
    RaydiumPool(RaydiumPoolCreatedEvent),
    WalletSwap(WalletSwapEvent),
    LiquidityChange(LiquidityChangeEvent),
}

impl ChainEvent {
    pub fn slot(&self) -> u64 {
        match self {
            ChainEvent::TokenLaunch(e) => e.slot,
            ChainEvent::Swap(e) => e.slot,
            ChainEvent::Migration(e) => e.slot,
            ChainEvent::RaydiumPool(e) => e.slot,
            ChainEvent::WalletSwap(e) => e.slot,
            ChainEvent::LiquidityChange(e) => e.slot,
        }
    }

    pub fn signature(&self) -> &str {
        match self {
            ChainEvent::TokenLaunch(e) => &e.signature,
            ChainEvent::Swap(e) => &e.signature,
            ChainEvent::Migration(e) => &e.signature,
            ChainEvent::RaydiumPool(e) => &e.signature,
            ChainEvent::WalletSwap(e) => &e.signature,
            ChainEvent::LiquidityChange(e) => &e.signature,
        }
    }
}

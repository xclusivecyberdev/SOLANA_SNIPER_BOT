use anyhow::{anyhow, Result};
use solana_sdk::signature::Keypair;
use solana_sdk::signer::Signer;
use zeroize::Zeroizing;
use bs58;

pub enum WalletProvisionMethod {
    Generate,
    ImportBase58(Zeroizing<String>),
    ImportMnemonic(Zeroizing<String>),
}

/// A zeroize-on-drop wrapper around a Solana keypair
pub struct BotKeypair {
    inner: Keypair,
    secret_bytes: Zeroizing<[u8; 64]>,
}

impl BotKeypair {
    /// Generate a fresh random keypair
    pub fn generate() -> Result<Self> {
        let keypair = Keypair::new();
        let secret_bytes = Zeroizing::new(*keypair.secret().as_bytes_array());
        // Re-derive full 64-byte seed+pubkey form
        let full = keypair.to_bytes();
        let mut arr = [0u8; 64];
        arr.copy_from_slice(&full);
        Ok(Self {
            inner: keypair,
            secret_bytes: Zeroizing::new(arr),
        })
    }

    /// Import from a base58-encoded private key (as Phantom exports)
    pub fn from_base58(b58: &str) -> Result<Self> {
        let bytes = bs58::decode(b58).into_vec()
            .map_err(|e| anyhow!("Invalid base58 key: {e}"))?;

        let keypair = match bytes.len() {
            32 => {
                // 32-byte secret seed
                Keypair::from_bytes(&{
                    let kp = ed25519_dalek::SigningKey::from_bytes(
                        bytes.as_slice().try_into()
                            .map_err(|_| anyhow!("Invalid secret key length"))?
                    );
                    let mut full = [0u8; 64];
                    full[..32].copy_from_slice(kp.as_bytes());
                    full[32..].copy_from_slice(kp.verifying_key().as_bytes());
                    full
                }).map_err(|e| anyhow!("Failed to construct keypair: {e}"))?
            }
            64 => {
                Keypair::from_bytes(bytes.as_slice().try_into()
                    .map_err(|_| anyhow!("Invalid key length"))?)
                    .map_err(|e| anyhow!("Failed to construct keypair: {e}"))?
            }
            _ => return Err(anyhow!("Expected 32 or 64 byte key, got {}", bytes.len())),
        };

        let full = keypair.to_bytes();
        let mut arr = [0u8; 64];
        arr.copy_from_slice(&full);
        Ok(Self {
            inner: keypair,
            secret_bytes: Zeroizing::new(arr),
        })
    }

    /// Import from a mnemonic phrase (BIP39, Solana derivation path m/44'/501'/0'/0')
    pub fn from_mnemonic(phrase: &str) -> Result<Self> {
        let keypair = crate::derivation::derive_keypair_from_mnemonic(phrase)?;
        let full = keypair.to_bytes();
        let mut arr = [0u8; 64];
        arr.copy_from_slice(&full);
        Ok(Self {
            inner: keypair,
            secret_bytes: Zeroizing::new(arr),
        })
    }

    /// The 64-byte keypair bytes (secret || public), zeroized when BotKeypair drops
    pub fn secret_bytes(&self) -> &Zeroizing<[u8; 64]> {
        &self.secret_bytes
    }

    pub fn pubkey(&self) -> solana_sdk::pubkey::Pubkey {
        self.inner.pubkey()
    }

    pub fn keypair(&self) -> &Keypair {
        &self.inner
    }

    /// Return the base58-encoded public address
    pub fn pubkey_base58(&self) -> String {
        self.inner.pubkey().to_string()
    }

    /// Return the base58-encoded secret key (for display during setup only)
    pub fn secret_base58(&self) -> Zeroizing<String> {
        Zeroizing::new(bs58::encode(&self.secret_bytes[..]).into_string())
    }

    /// Return BIP39 mnemonic for the 32-byte seed (first half of secret_bytes)
    pub fn to_mnemonic(&self) -> Result<Zeroizing<String>> {
        use bip39::{Mnemonic, Language};
        let seed_bytes: [u8; 32] = self.secret_bytes[..32].try_into()
            .map_err(|_| anyhow!("Invalid seed length"))?;
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &seed_bytes)
            .map_err(|e| anyhow!("Failed to generate mnemonic: {e}"))?;
        Ok(Zeroizing::new(mnemonic.to_string()))
    }
}

impl Drop for BotKeypair {
    fn drop(&mut self) {
        // secret_bytes is Zeroizing so it auto-zeroizes.
        // Also explicitly zeroize the inner keypair bytes.
        use zeroize::Zeroize;
        // We cannot access inner's raw bytes directly, but Zeroizing<[u8;64]> handles it.
        let _ = &self.secret_bytes;
    }
}

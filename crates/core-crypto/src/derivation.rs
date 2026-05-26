use anyhow::{anyhow, Result};
use solana_sdk::signature::Keypair;
use bip39::{Mnemonic, Language};
use hmac::Hmac;
use sha2::Sha512;
use zeroize::Zeroizing;

type HmacSha512 = hmac::Hmac<sha2::Sha512>;
use hmac::Mac;

/// Derive a Solana keypair from a BIP39 mnemonic using the standard derivation path
/// m/44'/501'/0'/0' (Ed25519 SLIP-0010)
pub fn derive_keypair_from_mnemonic(phrase: &str) -> Result<Keypair> {
    let mnemonic = Mnemonic::parse_in_normalized(Language::English, phrase)
        .map_err(|e| anyhow!("Invalid mnemonic: {e}"))?;

    // BIP39 seed (no passphrase)
    let seed = Zeroizing::new(mnemonic.to_seed(""));

    // SLIP-0010 Ed25519 derivation for m/44'/501'/0'/0'
    let path: &[u32] = &[
        0x8000_002c, // 44'
        0x8000_01f5, // 501'
        0x8000_0000, // 0'
        0x8000_0000, // 0'
    ];

    let derived = slip10_derive(&seed, path)?;
    let secret_key: [u8; 32] = derived[..32].try_into()
        .map_err(|_| anyhow!("Invalid derived key length"))?;

    let signing_key = ed25519_dalek::SigningKey::from_bytes(&secret_key);
    let mut full = [0u8; 64];
    full[..32].copy_from_slice(signing_key.as_bytes());
    full[32..].copy_from_slice(signing_key.verifying_key().as_bytes());

    Keypair::from_bytes(&full).map_err(|e| anyhow!("Failed to construct keypair: {e}"))
}

/// SLIP-0010 Ed25519 hierarchical key derivation
fn slip10_derive(seed: &[u8], path: &[u32]) -> Result<Zeroizing<Vec<u8>>> {
    let mut mac = HmacSha512::new_from_slice(b"ed25519 seed")
        .map_err(|_| anyhow!("HMAC init failed"))?;
    mac.update(seed);
    let result = mac.finalize().into_bytes();

    let mut il = Zeroizing::new(result[..32].to_vec());
    let mut ir = Zeroizing::new(result[32..].to_vec());

    for &index in path {
        let mut data = Zeroizing::new(vec![0u8; 37]);
        data[0] = 0x00;
        data[1..33].copy_from_slice(&il);
        data[33..37].copy_from_slice(&index.to_be_bytes());

        let mut child_mac = HmacSha512::new_from_slice(&ir)
            .map_err(|_| anyhow!("HMAC init failed for child"))?;
        child_mac.update(&data);
        let child_result = child_mac.finalize().into_bytes();

        il = Zeroizing::new(child_result[..32].to_vec());
        ir = Zeroizing::new(child_result[32..].to_vec());
    }

    Ok(il)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mnemonic_derivation_deterministic() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let kp1 = derive_keypair_from_mnemonic(phrase).unwrap();
        let kp2 = derive_keypair_from_mnemonic(phrase).unwrap();
        assert_eq!(kp1.pubkey(), kp2.pubkey());
    }
}

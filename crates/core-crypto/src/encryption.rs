use anyhow::{anyhow, Result};
use argon2::{Argon2, Params, Algorithm, Version};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use aes_gcm::aead::{Aead, KeyInit};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Argon2id parameters: 64 MB memory, 3 iterations, parallelism 4
const ARGON2_MEMORY_KB: u32 = 65536; // 64 MB
const ARGON2_ITERATIONS: u32 = 3;
const ARGON2_PARALLELISM: u32 = 4;
const SALT_LEN: usize = 32;
const NONCE_LEN: usize = 12;

#[derive(Debug, Serialize, Deserialize)]
pub struct EncryptedWallet {
    /// Argon2id salt (base64)
    pub salt: String,
    /// AES-256-GCM nonce (base64)
    pub nonce: String,
    /// Ciphertext (base64)
    pub ciphertext: String,
    /// Version tag for future migration
    pub version: u8,
}

/// Encrypt a 64-byte keypair with the user passphrase
pub fn encrypt_keypair(keypair_bytes: &[u8; 64], passphrase: &str) -> Result<EncryptedWallet> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    let mut salt = [0u8; SALT_LEN];
    rand::thread_rng().fill_bytes(&mut salt);

    let key_bytes = derive_key(&salt, passphrase)?;
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);

    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher.encrypt(nonce, keypair_bytes.as_ref())
        .map_err(|e| anyhow!("Encryption failed: {e}"))?;

    Ok(EncryptedWallet {
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce_bytes),
        ciphertext: STANDARD.encode(ciphertext),
        version: 1,
    })
}

/// Decrypt the wallet blob using the passphrase. Returns zeroized bytes.
pub fn decrypt_keypair(wallet: &EncryptedWallet, passphrase: &str) -> Result<Zeroizing<[u8; 64]>> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    let salt: Vec<u8> = STANDARD.decode(&wallet.salt)
        .map_err(|_| anyhow!("Invalid salt encoding"))?;
    let nonce_bytes: Vec<u8> = STANDARD.decode(&wallet.nonce)
        .map_err(|_| anyhow!("Invalid nonce encoding"))?;
    let ciphertext: Vec<u8> = STANDARD.decode(&wallet.ciphertext)
        .map_err(|_| anyhow!("Invalid ciphertext encoding"))?;

    let key_bytes = derive_key(&salt, passphrase)?;
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher.decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| anyhow!("Decryption failed — wrong passphrase or corrupted file"))?;

    if plaintext.len() != 64 {
        return Err(anyhow!("Unexpected decrypted key length: {}", plaintext.len()));
    }

    let mut arr = Zeroizing::new([0u8; 64]);
    arr.copy_from_slice(&plaintext);
    Ok(arr)
}

fn derive_key(salt: &[u8], passphrase: &str) -> Result<Zeroizing<[u8; 32]>> {
    let params = Params::new(ARGON2_MEMORY_KB, ARGON2_ITERATIONS, ARGON2_PARALLELISM, Some(32))
        .map_err(|e| anyhow!("Argon2 params error: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = Zeroizing::new([0u8; 32]);
    argon2.hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|e| anyhow!("Argon2 hashing failed: {e}"))?;

    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let keypair_bytes = [42u8; 64];
        let passphrase = "test-passphrase-secure";

        let encrypted = encrypt_keypair(&keypair_bytes, passphrase).unwrap();
        let decrypted = decrypt_keypair(&encrypted, passphrase).unwrap();

        assert_eq!(decrypted.as_ref(), &keypair_bytes);
    }

    #[test]
    fn test_wrong_passphrase_fails() {
        let keypair_bytes = [42u8; 64];
        let encrypted = encrypt_keypair(&keypair_bytes, "correct-pass").unwrap();
        let result = decrypt_keypair(&encrypted, "wrong-pass");
        assert!(result.is_err());
    }
}

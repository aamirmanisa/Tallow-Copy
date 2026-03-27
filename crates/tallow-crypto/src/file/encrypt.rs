//! File encryption

use crate::error::Result;
use crate::hash::blake3;
use crate::symmetric::{aes_encrypt, chacha_encrypt, CipherSuite};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

/// Encrypted file chunk
#[derive(Clone, Serialize, Deserialize)]
pub struct EncryptedChunk {
    /// Zero-based sequential position of this chunk within the file
    pub index: u64,
    /// AES-256-GCM encrypted chunk data including authentication tag
    pub ciphertext: Vec<u8>,
    /// BLAKE3 hash of the ciphertext for integrity verification
    pub hash: [u8; 32],
}

/// File encryptor
pub struct FileEncryptor {
    key: [u8; 32],
    /// Cipher suite used for chunk encryption
    cipher: CipherSuite,
}

impl Drop for FileEncryptor {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

impl FileEncryptor {
    /// Create a new file encryptor
    pub fn new(key: [u8; 32], cipher: CipherSuite) -> Self {
        Self { key, cipher }
    }

    /// Encrypt a chunk
    pub fn encrypt_chunk(&self, chunk_data: &[u8], chunk_index: u64) -> Result<EncryptedChunk> {
        encrypt_chunk(&self.key, chunk_data, chunk_index, self.cipher)
    }
}

/// Encrypt a single file chunk
///
/// # Arguments
///
/// * `key` - Encryption key
/// * `chunk_data` - Chunk data to encrypt
/// * `chunk_index` - Index of this chunk
/// * `cipher` - Cipher suite to use for encryption
///
/// # Returns
///
/// Encrypted chunk with metadata
pub fn encrypt_chunk(
    key: &[u8; 32],
    chunk_data: &[u8],
    chunk_index: u64,
    cipher: CipherSuite,
) -> Result<EncryptedChunk> {
    // Derive chunk-specific key
    let mut kdf_input = Vec::new();
    kdf_input.extend_from_slice(key);
    kdf_input.extend_from_slice(&chunk_index.to_le_bytes());
    let mut chunk_key = blake3::derive_key("chunk_encryption", &kdf_input);
    kdf_input.zeroize(); // Zeroize KDF input containing master key

    // Derive nonce from chunk index
    let mut nonce = [0u8; 12];
    nonce[..8].copy_from_slice(&chunk_index.to_le_bytes());

    // Encrypt using the selected cipher suite
    let ciphertext = match cipher {
        CipherSuite::Aes256Gcm => {
            aes_encrypt(&chunk_key, &nonce, chunk_data, &chunk_index.to_le_bytes())?
        }
        CipherSuite::ChaCha20Poly1305 => {
            chacha_encrypt(&chunk_key, &nonce, chunk_data, &chunk_index.to_le_bytes())?
        }
        #[cfg(feature = "aegis")]
        CipherSuite::Aegis256 => {
            let mut nonce32 = [0u8; 32];
            nonce32[..12].copy_from_slice(&nonce);
            crate::symmetric::aegis::encrypt(
                &chunk_key,
                &nonce32,
                chunk_data,
                &chunk_index.to_le_bytes(),
            )?
        }
    };

    chunk_key.zeroize(); // Zeroize derived chunk key

    // Hash for integrity
    let hash = blake3::hash(&ciphertext);

    Ok(EncryptedChunk {
        index: chunk_index,
        ciphertext,
        hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_chunk() {
        let key = [0u8; 32];
        let data = b"chunk data here";
        let index = 0;

        let encrypted = encrypt_chunk(&key, data, index, CipherSuite::Aes256Gcm).unwrap();
        assert_eq!(encrypted.index, index);
        assert!(!encrypted.ciphertext.is_empty());
    }

    #[test]
    fn test_encrypt_chunk_chacha() {
        let key = [0u8; 32];
        let data = b"chunk data here";
        let index = 0;

        let encrypted = encrypt_chunk(&key, data, index, CipherSuite::ChaCha20Poly1305).unwrap();
        assert_eq!(encrypted.index, index);
        assert!(!encrypted.ciphertext.is_empty());
    }
}

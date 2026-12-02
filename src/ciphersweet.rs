//! Field encryption and blind indexes compatible with paragonie/ciphersweet v4 (`ModernCrypto` backend).
//!
//! The PHP app stores `users.email` and `users.public_key` as `nacl:` ciphertexts and keeps one
//! blind index per field in `blind_indexes`. This module reads and writes both formats so the two
//! apps can share the same rows. Only the blind index configuration the PHP app uses is supported:
//! 256 bits, slow hash, no transformations. The framework's encryption (encryption.md) is
//! AES-256 with its own envelope, so it cannot read these columns.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use blake2::{Blake2b128, Digest};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use laravel::config::Section;
use laravel::container::singleton;
use sha2::{Sha256, Sha384};
use zeroize::{Zeroize, Zeroizing};

use crate::config::services::CipherSweetConfig;

const MAGIC_HEADER: &str = "nacl:";
const NONCE_SIZE: usize = 24;
const TAG_SIZE: usize = 16;
const KEY_SIZE: usize = 32;
const DS_BIDX: [u8; 32] = [0x7E; 32];
const DS_FENC: [u8; 32] = [0xB4; 32];

// ModernCrypto takes these from sodium_compat's constants, not ext-sodium's (2 ops, 64 MiB).
const PWHASH_OPSLIMIT: u32 = 4;
const PWHASH_MEMLIMIT_KIB: u32 = 33_554_432 / 1024;

const BASE64_URL_SAFE: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new()
        .with_encode_padding(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CipherSweetError {
    #[error("the CipherSweet key must be 64 hex characters, 44 base64url characters or 32 raw bytes")]
    InvalidKey,
    #[error("the ciphertext does not start with the `nacl:` header")]
    InvalidHeader,
    #[error("the ciphertext is not valid base64url")]
    InvalidEncoding,
    #[error("the ciphertext is too short")]
    TooShort,
    #[error("the ciphertext failed authentication")]
    Authentication,
    #[error("the plaintext is not valid UTF-8")]
    InvalidUtf8,
    #[error("the operating system's random number generator failed")]
    Random,
    #[error("the blind index hash failed")]
    Hash,
}

/// The root key, from which every field and blind index key is derived.
pub struct CipherSweet {
    root_key: Zeroizing<[u8; KEY_SIZE]>,
}

/// Only what reads or writes an encrypted column needs the key, so a missing key fails there.
#[singleton]
async fn ciphersweet(config: Section<CipherSweetConfig>) -> laravel::Result<CipherSweet> {
    let key = config
        .key
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("CIPHERSWEET_KEY is not set"))?;

    Ok(CipherSweet::from_key(key)?)
}

impl CipherSweet {
    /// Accepts the same key formats as paragonie's `StringProvider`.
    pub fn from_key(key: &str) -> Result<Self, CipherSweetError> {
        let decoded = Zeroizing::new(match key.len() {
            64 => hex::decode(key).map_err(|_| CipherSweetError::InvalidKey)?,
            44 => BASE64_URL_SAFE.decode(key).map_err(|_| CipherSweetError::InvalidKey)?,
            32 => key.as_bytes().to_vec(),
            _ => return Err(CipherSweetError::InvalidKey),
        });

        let root_key: [u8; KEY_SIZE] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| CipherSweetError::InvalidKey)?;

        Ok(Self {
            root_key: Zeroizing::new(root_key),
        })
    }

    pub fn field(&self, table: &str, field: &str) -> EncryptedField {
        EncryptedField {
            table: table.to_owned(),
            field: field.to_owned(),
            encryption_key: self.derive(table, &DS_FENC, field),
            blind_index_root_key: self.derive(table, &DS_BIDX, field),
        }
    }

    fn derive(&self, table: &str, domain: &[u8], field: &str) -> Zeroizing<[u8; KEY_SIZE]> {
        let info = [domain, field.as_bytes()].concat();
        let mut key = Zeroizing::new([0u8; KEY_SIZE]);

        Hkdf::<Sha384>::new(Some(table.as_bytes()), self.root_key.as_slice())
            .expand(&info, key.as_mut_slice())
            .expect("32 bytes is a valid HKDF-SHA384 output length");

        key
    }
}

/// One encrypted column of one table, like paragonie's `EncryptedRow` field without AAD.
pub struct EncryptedField {
    table: String,
    field: String,
    encryption_key: Zeroizing<[u8; KEY_SIZE]>,
    blind_index_root_key: Zeroizing<[u8; KEY_SIZE]>,
}

impl EncryptedField {
    pub fn encrypt(&self, plaintext: &str) -> Result<String, CipherSweetError> {
        let mut nonce = [0u8; NONCE_SIZE];
        getrandom::fill(&mut nonce).map_err(|_| CipherSweetError::Random)?;

        let sealed = self
            .cipher()
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: &nonce,
                },
            )
            .expect("XChaCha20-Poly1305 accepts any in-memory plaintext");

        Ok(format!(
            "{MAGIC_HEADER}{}",
            BASE64_URL_SAFE.encode([nonce.as_slice(), &sealed].concat())
        ))
    }

    pub fn decrypt(&self, ciphertext: &str) -> Result<String, CipherSweetError> {
        let encoded = ciphertext
            .strip_prefix(MAGIC_HEADER)
            .ok_or(CipherSweetError::InvalidHeader)?;
        let decoded = BASE64_URL_SAFE
            .decode(encoded)
            .map_err(|_| CipherSweetError::InvalidEncoding)?;
        if decoded.len() < NONCE_SIZE + TAG_SIZE {
            return Err(CipherSweetError::TooShort);
        }

        let (nonce, sealed) = decoded.split_at(NONCE_SIZE);
        let nonce: [u8; NONCE_SIZE] = nonce.try_into().expect("split at the nonce size");
        let plaintext = self
            .cipher()
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: sealed,
                    aad: &nonce,
                },
            )
            .map_err(|_| CipherSweetError::Authentication)?;

        String::from_utf8(plaintext).map_err(|error| {
            error.into_bytes().zeroize();
            CipherSweetError::InvalidUtf8
        })
    }

    /// The lowercase hex value PHP stores in `blind_indexes.value`. A `NULL` column is indexed as `""`.
    pub fn blind_index(&self, index: &str, plaintext: &str) -> Result<String, CipherSweetError> {
        let sub_key = self.blind_index_sub_key(index);
        let salt = Blake2b128::digest(sub_key.as_slice());
        let params =
            Params::new(PWHASH_MEMLIMIT_KIB, PWHASH_OPSLIMIT, 1, Some(KEY_SIZE)).map_err(|_| CipherSweetError::Hash)?;
        let mut hash = Zeroizing::new([0u8; KEY_SIZE]);

        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(plaintext.as_bytes(), &salt, hash.as_mut_slice())
            .map_err(|_| CipherSweetError::Hash)?;

        Ok(hex::encode(hash.as_slice()))
    }

    fn blind_index_sub_key(&self, index: &str) -> Zeroizing<[u8; KEY_SIZE]> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.blind_index_root_key.as_slice())
            .expect("HMAC accepts keys of any length");
        mac.update(&pack(&[&self.table, &self.field, index]));

        Zeroizing::new(mac.finalize().into_bytes().into())
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&(*self.encryption_key).into())
    }
}

/// paragonie's `Util::pack`: a little-endian u32 count, then each piece prefixed by its u64 length.
fn pack(pieces: &[&str]) -> Vec<u8> {
    let mut output = (pieces.len() as u32).to_le_bytes().to_vec();
    for piece in pieces {
        output.extend_from_slice(&(piece.len() as u64).to_le_bytes());
        output.extend_from_slice(piece.as_bytes());
    }

    output
}

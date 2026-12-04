//! defuse/php-encryption v2 with a password, the way league/oauth2-server encrypts authorization
//! codes and refresh tokens under Passport's key (`Crypto::encryptWithPassword`), so codes and
//! tokens issued by the PHP app decrypt here and the other way round.

use aes::Aes256;
use aes::cipher::{KeyIvInit, StreamCipher};
use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// `Core::CURRENT_VERSION`.
const VERSION: [u8; 4] = [0xDE, 0xF5, 0x02, 0x00];
const SALT_SIZE: usize = 32;
const IV_SIZE: usize = 16;
const MAC_SIZE: usize = 32;
const KEY_SIZE: usize = 32;
/// `KeyOrPassword::PBKDF2_ITERATIONS`.
const ITERATIONS: u32 = 100_000;

/// `WrongKeyOrModifiedCiphertextException`: bad hex, too short, wrong header or a MAC that does
/// not match.
#[derive(Debug, thiserror::Error)]
#[error("the ciphertext was not encrypted with this password, or it was modified")]
pub struct WrongKeyOrModifiedCiphertext;

/// `Crypto::encryptWithPassword($plaintext, $password)`, hex encoded.
pub fn encrypt(plaintext: &str, password: &[u8]) -> String {
    let mut salt = [0u8; SALT_SIZE];
    let mut iv = [0u8; IV_SIZE];
    getrandom::fill(&mut salt).expect("the operating system's random source is available");
    getrandom::fill(&mut iv).expect("the operating system's random source is available");
    let (authentication, encryption) = derive_keys(password, &salt);

    let mut message = Vec::with_capacity(VERSION.len() + SALT_SIZE + IV_SIZE + plaintext.len() + MAC_SIZE);
    message.extend_from_slice(&VERSION);
    message.extend_from_slice(&salt);
    message.extend_from_slice(&iv);
    let start = message.len();
    message.extend_from_slice(plaintext.as_bytes());
    keystream(&encryption, &iv, &mut message[start..]);
    let mac = mac(&authentication, &message);
    message.extend_from_slice(&mac);

    hex::encode(message)
}

/// `Crypto::decryptWithPassword($ciphertext, $password)`.
pub fn decrypt(ciphertext: &str, password: &[u8]) -> Result<String, WrongKeyOrModifiedCiphertext> {
    let message = hex::decode(ciphertext).map_err(|_| WrongKeyOrModifiedCiphertext)?;
    if message.len() < VERSION.len() + SALT_SIZE + IV_SIZE + MAC_SIZE || message[..VERSION.len()] != VERSION {
        return Err(WrongKeyOrModifiedCiphertext);
    }
    let (signed, expected) = message.split_at(message.len() - MAC_SIZE);
    let salt = &signed[VERSION.len()..VERSION.len() + SALT_SIZE];
    let iv = &signed[VERSION.len() + SALT_SIZE..VERSION.len() + SALT_SIZE + IV_SIZE];
    let (authentication, encryption) = derive_keys(password, salt);
    if !bool::from(mac(&authentication, signed).ct_eq(expected)) {
        return Err(WrongKeyOrModifiedCiphertext);
    }

    let mut plaintext = signed[VERSION.len() + SALT_SIZE + IV_SIZE..].to_vec();
    keystream(&encryption, iv, &mut plaintext);

    String::from_utf8(plaintext).map_err(|_| WrongKeyOrModifiedCiphertext)
}

/// `KeyOrPassword::deriveKeys` for a password: PBKDF2-SHA256 over the password's SHA-256, then
/// HKDF with the salt for the authentication and the encryption key.
fn derive_keys(password: &[u8], salt: &[u8]) -> ([u8; KEY_SIZE], [u8; KEY_SIZE]) {
    let prekey = pbkdf2(&Sha256::digest(password), salt);
    let hkdf = Hkdf::<Sha256>::new(Some(salt), &prekey);
    let mut authentication = [0u8; KEY_SIZE];
    let mut encryption = [0u8; KEY_SIZE];
    hkdf.expand(b"DefusePHP|V2|KeyForAuthentication", &mut authentication)
        .expect("32 bytes is a valid HKDF-SHA256 length");
    hkdf.expand(b"DefusePHP|V2|KeyForEncryption", &mut encryption)
        .expect("32 bytes is a valid HKDF-SHA256 length");

    (authentication, encryption)
}

/// PBKDF2-HMAC-SHA256 for one 32-byte block (RFC 8018).
fn pbkdf2(password: &[u8], salt: &[u8]) -> [u8; KEY_SIZE] {
    let keyed = <Hmac<Sha256> as KeyInit>::new_from_slice(password).expect("HMAC takes a key of any length");
    let mut first = keyed.clone();
    first.update(salt);
    first.update(&1u32.to_be_bytes());
    let mut block: [u8; KEY_SIZE] = first.finalize().into_bytes().into();
    let mut output = block;
    for _ in 1..ITERATIONS {
        let mut next = keyed.clone();
        next.update(&block);
        block = next.finalize().into_bytes().into();
        for (out, byte) in output.iter_mut().zip(block) {
            *out ^= byte;
        }
    }

    output
}

fn keystream(key: &[u8; KEY_SIZE], iv: &[u8], data: &mut [u8]) {
    ctr::Ctr128BE::<Aes256>::new_from_slices(key, iv)
        .expect("a 32-byte key and a 16-byte iv")
        .apply_keystream(data);
}

fn mac(key: &[u8; KEY_SIZE], message: &[u8]) -> [u8; MAC_SIZE] {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(message);
    mac.finalize().into_bytes().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &[u8] = b"kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk";

    /// `Crypto::encryptWithPassword('{"client_id":"x","expire_time":1}', str_repeat('k', 32))`,
    /// run against the PHP app's vendor/defuse/php-encryption on 2026-12-03.
    const FROM_PHP: &str = "def5020083ffb869eae669705ad930163cf2ca177da3be3bc205204311d03350312d6ba2823e059dd730668d83f434e957883a3347b8cdbc1c86d25aef9b6dfd47214e613cb5567b6be78d00a975ef418246140b95e889f9dfab82a28b6fff175966639ef5be05121af0f09fa9b2587bf981538b58";

    #[test]
    fn decrypts_what_php_encrypted() {
        assert_eq!(
            decrypt(FROM_PHP, PASSWORD).unwrap(),
            r#"{"client_id":"x","expire_time":1}"#
        );
    }

    #[test]
    fn round_trips_and_rejects_tampering() {
        let ciphertext = encrypt("payload", PASSWORD);
        assert!(ciphertext.starts_with("def50200"));
        assert_eq!(decrypt(&ciphertext, PASSWORD).unwrap(), "payload");
        assert!(decrypt(&ciphertext, b"other").is_err());

        let mut tampered = ciphertext.into_bytes();
        let last = tampered.len() - 1;
        tampered[last] = if tampered[last] == b'0' { b'1' } else { b'0' };
        assert!(decrypt(std::str::from_utf8(&tampered).unwrap(), PASSWORD).is_err());
        assert!(decrypt("zz", PASSWORD).is_err());
    }
}

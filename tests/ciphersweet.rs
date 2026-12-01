use app::services::ciphersweet::{CipherSweet, CipherSweetError, EncryptedField};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    table: String,
    key: String,
    null_indexes: Indexes,
    vectors: Vec<Vector>,
}

#[derive(Deserialize)]
struct Indexes {
    public_key_index: String,
    email_index: String,
}

#[derive(Deserialize)]
struct Vector {
    plaintext: String,
    public_key_ciphertext: String,
    email_ciphertext: String,
    public_key_index: String,
    email_index: String,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("fixtures/ciphersweet_vectors.json")).unwrap()
}

fn fields(fixture: &Fixture, key: &str) -> (EncryptedField, EncryptedField) {
    let engine = CipherSweet::from_key(key).unwrap();

    (
        engine.field(&fixture.table, "public_key"),
        engine.field(&fixture.table, "email"),
    )
}

#[test]
fn ciphersweet_decrypts_php_ciphertexts() {
    let fixture = fixture();
    let (public_key, email) = fields(&fixture, &fixture.key);

    for vector in &fixture.vectors {
        assert_eq!(
            public_key.decrypt(&vector.public_key_ciphertext).unwrap(),
            vector.plaintext
        );
        assert_eq!(email.decrypt(&vector.email_ciphertext).unwrap(), vector.plaintext);
    }
}

#[test]
fn ciphersweet_computes_php_blind_indexes() {
    let fixture = fixture();
    let (public_key, email) = fields(&fixture, &fixture.key);

    for vector in &fixture.vectors {
        assert_eq!(
            public_key.blind_index("public_key_index", &vector.plaintext).unwrap(),
            vector.public_key_index
        );
        assert_eq!(
            email.blind_index("email_index", &vector.plaintext).unwrap(),
            vector.email_index
        );
    }
    assert_eq!(
        public_key.blind_index("public_key_index", "").unwrap(),
        fixture.null_indexes.public_key_index
    );
    assert_eq!(
        email.blind_index("email_index", "").unwrap(),
        fixture.null_indexes.email_index
    );
}

#[test]
fn ciphersweet_accepts_the_base64url_key_format() {
    let fixture = fixture();
    let base64_key = URL_SAFE.encode(hex::decode(&fixture.key).unwrap());
    let (_, email) = fields(&fixture, &base64_key);
    let vector = &fixture.vectors[1];

    assert_eq!(email.decrypt(&vector.email_ciphertext).unwrap(), vector.plaintext);
}

#[test]
fn ciphersweet_round_trips_its_own_ciphertexts() {
    let fixture = fixture();
    let (public_key, email) = fields(&fixture, &fixture.key);
    let ciphertext = email.encrypt("grüße@bücher.de").unwrap();

    assert!(ciphertext.starts_with("nacl:"));
    assert_ne!(ciphertext, email.encrypt("grüße@bücher.de").unwrap());
    assert_eq!(email.decrypt(&ciphertext).unwrap(), "grüße@bücher.de");
    assert_eq!(public_key.decrypt(&ciphertext), Err(CipherSweetError::Authentication));
}

#[test]
fn ciphersweet_rejects_invalid_keys_and_ciphertexts() {
    let fixture = fixture();
    let (_, email) = fields(&fixture, &fixture.key);
    let ciphertext = &fixture.vectors[1].email_ciphertext;
    let mut tampered = ciphertext.clone().into_bytes();
    tampered[10] = if tampered[10] == b'A' { b'B' } else { b'A' };

    assert!(matches!(
        CipherSweet::from_key("too short"),
        Err(CipherSweetError::InvalidKey)
    ));
    assert!(matches!(
        CipherSweet::from_key(&"z".repeat(64)),
        Err(CipherSweetError::InvalidKey)
    ));
    assert_eq!(
        email.decrypt(&String::from_utf8(tampered).unwrap()),
        Err(CipherSweetError::Authentication)
    );
    assert_eq!(
        email.decrypt(&ciphertext.replacen("nacl:", "fips:", 1)),
        Err(CipherSweetError::InvalidHeader)
    );
    assert_eq!(email.decrypt("nacl:AAAA"), Err(CipherSweetError::TooShort));
    assert_eq!(
        email.decrypt("nacl:not base64!"),
        Err(CipherSweetError::InvalidEncoding)
    );
    assert_eq!(
        CipherSweet::from_key(&fixture.key)
            .unwrap()
            .field("other_table", "email")
            .decrypt(ciphertext),
        Err(CipherSweetError::Authentication)
    );
}

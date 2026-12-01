use std::num::NonZeroUsize;
use std::ops::AddAssign;
use std::thread;

use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::db;

use crate::config::services::CipherSweetConfig;
use crate::services::ciphersweet::{CipherSweet, EncryptedField};

const USER_MORPH_TYPE: &str = "App\\Models\\User";

#[derive(db::FromRow)]
struct EncryptedUser {
    email: Option<String>,
    public_key: Option<String>,
    email_index: Option<String>,
    public_key_index: Option<String>,
}

#[derive(Default)]
struct Tally {
    checked: u64,
    matches: u64,
    mismatches: u64,
    decrypt_failures: u64,
    missing_indexes: u64,
    null_matches: u64,
    null_mismatches: u64,
}

/// Decrypt every encrypted user field and compare its recomputed blind index with the stored one.
#[command("ciphersweet:verify")]
async fn verify(console: &mut Console, config: Section<CipherSweetConfig>) -> laravel::Result<u8> {
    let Some(key) = config.key.as_deref() else {
        console.error("CIPHERSWEET_KEY is not set.");

        return Ok(1);
    };
    let engine = CipherSweet::from_key(key)?;

    let morph_type = USER_MORPH_TYPE;
    let users = db::query!(
        "SELECT u.email, u.public_key, e.value AS email_index, p.value AS public_key_index
        FROM users u
        LEFT JOIN blind_indexes e
            ON e.indexable_type = {morph_type} AND e.indexable_id = u.id AND e.name = 'email_index'
        LEFT JOIN blind_indexes p
            ON p.indexable_type = {morph_type} AND p.indexable_id = u.id AND p.name = 'public_key_index'
        ORDER BY u.id"
    )
    .select_as::<EncryptedUser>()
    .await?;
    let orphans = db::query!(
        "SELECT COUNT(*) FROM blind_indexes b
        WHERE b.indexable_type = {morph_type}
            AND NOT EXISTS (SELECT 1 FROM users u WHERE u.id = b.indexable_id)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    console.info(format!("Checking {} users...", users.len()));
    let email = tally(
        &engine.field("users", "email"),
        "email_index",
        users
            .iter()
            .map(|user| (user.email.as_deref(), user.email_index.as_deref())),
    );
    let public_key = tally(
        &engine.field("users", "public_key"),
        "public_key_index",
        users
            .iter()
            .map(|user| (user.public_key.as_deref(), user.public_key_index.as_deref())),
    );

    console.table(
        [
            "Index",
            "Checked",
            "Matches",
            "Mismatches",
            "Decrypt failures",
            "Missing index",
            "NULL matches",
            "NULL mismatches",
        ],
        [("email_index", &email), ("public_key_index", &public_key)].map(|(name, tally)| {
            [
                name.to_owned(),
                tally.checked.to_string(),
                tally.matches.to_string(),
                tally.mismatches.to_string(),
                tally.decrypt_failures.to_string(),
                tally.missing_indexes.to_string(),
                tally.null_matches.to_string(),
                tally.null_mismatches.to_string(),
            ]
        }),
    );
    console.line(format!("Blind index rows without a user: {orphans}"));

    Ok(u8::from(!(email.is_clean() && public_key.is_clean())))
}

/// Each pair is a stored ciphertext and the blind index stored for it...
fn tally<'a>(
    field: &EncryptedField,
    index: &str,
    rows: impl Iterator<Item = (Option<&'a str>, Option<&'a str>)>,
) -> Tally {
    let rows: Vec<_> = rows.collect();
    let workers = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    let chunk_size = rows.len().div_ceil(workers).max(1);
    let null_index = field.blind_index(index, "").ok();
    let null_index = null_index.as_deref();

    thread::scope(|scope| {
        rows.chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    let mut tally = Tally::default();
                    for &(ciphertext, stored) in chunk {
                        tally.record(field, index, null_index, ciphertext, stored);
                    }
                    tally
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .fold(Tally::default(), |mut total, worker| {
                total += worker.join().expect("a blind index worker panicked");
                total
            })
    })
}

impl Tally {
    fn record(
        &mut self,
        field: &EncryptedField,
        index: &str,
        null_index: Option<&str>,
        ciphertext: Option<&str>,
        stored: Option<&str>,
    ) {
        let Some(ciphertext) = ciphertext else {
            match stored {
                Some(stored) if null_index == Some(stored) => self.null_matches += 1,
                Some(_) => self.null_mismatches += 1,
                None => self.missing_indexes += 1,
            }
            return;
        };

        self.checked += 1;
        let Ok(plaintext) = field.decrypt(ciphertext).map(zeroize::Zeroizing::new) else {
            self.decrypt_failures += 1;
            return;
        };
        let Some(stored) = stored else {
            self.missing_indexes += 1;
            return;
        };

        match field.blind_index(index, &plaintext) {
            Ok(computed) if computed == stored => self.matches += 1,
            _ => self.mismatches += 1,
        }
    }

    fn is_clean(&self) -> bool {
        self.mismatches == 0 && self.decrypt_failures == 0 && self.missing_indexes == 0 && self.null_mismatches == 0
    }
}

impl AddAssign for Tally {
    fn add_assign(&mut self, other: Self) {
        self.checked += other.checked;
        self.matches += other.matches;
        self.mismatches += other.mismatches;
        self.decrypt_failures += other.decrypt_failures;
        self.missing_indexes += other.missing_indexes;
        self.null_matches += other.null_matches;
        self.null_mismatches += other.null_mismatches;
    }
}

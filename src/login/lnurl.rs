//! LNURL-auth (LUD-04): the wallet signs the login page's `k1` with its linking key and calls
//! `/api/lnurl-auth-callback`; the page then finds a `LoginKey` for its `k1`.

use bech32::{Bech32, Hrp};
use k256::ecdsa::signature::hazmat::PrehashVerifier;
use k256::ecdsa::{Signature, VerifyingKey};
use k256::elliptic_curve::PrimeField;
use laravel::prelude::*;

use crate::models::User;

/// ezadr/lnurl-php `encodeUrl`: the URL's bytes in uppercase bech32 under the `lnurl` prefix.
pub fn encode(url: &str) -> String {
    bech32::encode_upper::<Bech32>(Hrp::parse_unchecked("lnurl"), url.as_bytes())
        .expect("a callback URL fits bech32's length limit")
}

/// The URL a wallet calls back with its signature over `k1`.
pub fn callback_url(k1: &str) -> String {
    crate::http::url::to(&format!("api/lnurl-auth-callback?tag=login&k1={k1}&action=login"))
}

/// What simplito/elliptic-php's `EC::verify` makes of a wallet's answer, as the PHP controller
/// reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Verified,
    /// `verify` returned `false`.
    NotVerified,
    /// PHP warned (undecodable hex, a read past the end of the DER), so Laravel threw an
    /// `ErrorException`.
    Incompatible,
    /// elliptic-php threw: the key is no curve point, or the signature no DER sequence.
    Unreadable,
}

impl Verdict {
    /// The `reason` of the PHP controller's `400` answer; `None` for a verified signature.
    pub fn reason(self) -> Option<&'static str> {
        match self {
            Self::Verified => None,
            Self::NotVerified => Some("Signature was NOT VERIFIED"),
            Self::Incompatible => Some("Wallet signature format incompatible. Please try a different wallet."),
            Self::Unreadable => Some("Authentication failed. Please try again."),
        }
    }
}

/// `lnurl\auth($k1, $sig, $key)`: an ECDSA signature over the 32 bytes of `k1`, DER-encoded, by
/// a SEC1 public key, all hex. Like elliptic-php it takes a high `s` (which k256 alone refuses)
/// and DER with redundant zero padding; the verification itself is k256's.
pub fn verify(k1: &str, signature: &str, key: &str) -> Verdict {
    let Ok(mut key) = hex::decode(key) else {
        return Verdict::Incompatible;
    };
    // elliptic-php reads 02/03 (compressed) and 04/06/07 (uncompressed, hybrid); SEC1's 05
    // (compact) is "Unknown point format" there.
    match key.first() {
        Some(0x06 | 0x07) => key[0] = 0x04,
        Some(0x02..=0x04) => {}
        _ => return Verdict::Unreadable,
    }
    let Ok(key) = VerifyingKey::from_sec1_bytes(&key) else {
        return Verdict::Unreadable;
    };
    let Ok(der) = hex::decode(signature) else {
        return Verdict::Incompatible;
    };
    let (r, s) = match import_der(&der) {
        Ok(scalars) => scalars,
        Err(verdict) => return verdict,
    };
    let (Some(r), Some(s)) = (scalar(&r), scalar(&s)) else {
        return Verdict::NotVerified;
    };
    let Ok(signature) = Signature::from_scalars(r, s) else {
        return Verdict::NotVerified;
    };
    let Ok(message) = hex::decode(k1) else {
        return Verdict::Incompatible;
    };

    match key.verify_prehash(&message, &signature.normalize_s()) {
        Ok(()) => Verdict::Verified,
        Err(_) => Verdict::NotVerified,
    }
}

/// A big-endian integer as a scalar in `[1, n)`, the range elliptic-php accepts for `r` and `s`.
fn scalar(bytes: &[u8]) -> Option<k256::FieldBytes> {
    let start = bytes.iter().position(|byte| *byte != 0).unwrap_or(bytes.len());
    let digits = &bytes[start..];
    if digits.is_empty() || digits.len() > 32 {
        return None;
    }

    let mut field = k256::FieldBytes::default();
    field[32 - digits.len()..].copy_from_slice(digits);
    let in_range = bool::from(k256::Scalar::from_repr(field).is_some());

    in_range.then_some(field)
}

/// elliptic-php's `Signature::_importDER`, as lenient as it is: lengths are only checked for the
/// whole sequence and for `s`, and padding is stripped by one byte at most. A read past the end
/// is where PHP warns.
fn import_der(data: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Verdict> {
    let at = |position: usize| data.get(position).copied().ok_or(Verdict::Incompatible);
    let length = |position: &mut usize| -> Result<usize, Verdict> {
        let initial = at(*position)?;
        *position += 1;
        if initial & 0x80 == 0 {
            return Ok(usize::from(initial));
        }
        let mut value = 0_usize;
        for _ in 0..initial & 0x0f {
            value = (value << 8) | usize::from(at(*position)?);
            *position += 1;
        }
        Ok(value)
    };
    let slice = |from: usize, len: usize| data.get(from..).map_or(&[][..], |rest| &rest[..len.min(rest.len())]);

    let mut place = 0;
    if at(place)? != 0x30 {
        return Err(Verdict::Unreadable);
    }
    place += 1;
    let len = length(&mut place)?;
    if len.saturating_add(place) != data.len() || at(place)? != 0x02 {
        return Err(Verdict::Unreadable);
    }
    place += 1;
    let r_len = length(&mut place)?;
    let r = slice(place, r_len);
    place = place.saturating_add(r_len);
    if at(place)? != 0x02 {
        return Err(Verdict::Unreadable);
    }
    place += 1;
    let s_len = length(&mut place)?;
    if data.len() != s_len.saturating_add(place) {
        return Err(Verdict::Unreadable);
    }
    let s = slice(place, s_len);

    Ok((strip_padding(r)?, strip_padding(s)?))
}

/// `if ($r[0] === 0 && ($r[1] & 0x80)) $r = array_slice($r, 1);`
fn strip_padding(component: &[u8]) -> Result<Vec<u8>, Verdict> {
    match component {
        [] | [0] => Err(Verdict::Incompatible),
        [0, next, ..] if next & 0x80 != 0 => Ok(component[1..].to_vec()),
        _ => Ok(component.to_vec()),
    }
}

/// The PHP controller's `findOrCreateUser`: a user who asked within five minutes to link a new
/// wallet with this `k1`, else the user of the linking key, else a new user for it.
pub async fn find_or_create_user(k1: &str, key: &str) -> laravel::Result<User> {
    let changing = User::query()
        .filter(User::change.eq(k1) & User::change_time.gt(laravel::now() - 5.minutes()))
        .first()
        .await?;
    if let Some(mut user) = changing {
        user.link_public_key(key).await?;
        return Ok(user);
    }

    if let Some(user) = User::find_by_public_key(key).await? {
        return Ok(user);
    }

    let email = format!("{}@portal.einundzwanzig.space", last_chars(key, 12));
    User::create_for_login(&email, Some(key), None).await
}

/// `str($value)->substr(-12)`.
pub(super) fn last_chars(value: &str, count: usize) -> &str {
    let start = value.char_indices().rev().nth(count - 1).map_or(0, |(index, _)| index);

    &value[start..]
}

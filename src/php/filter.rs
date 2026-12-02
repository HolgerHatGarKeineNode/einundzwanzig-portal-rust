//! PHP's `filter_var` validators.

/// `filter_var($value, FILTER_VALIDATE_INT)`, which Laravel's `integer` rule uses: optional
/// surrounding whitespace and sign, no leading zeros, within `i64`.
pub fn int(value: &str) -> Option<i64> {
    let value = value.trim_matches([' ', '\t', '\n', '\r', '\x0B']);
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);

    let canonical = digits == "0" || (!digits.starts_with('0') && !digits.is_empty());
    if !canonical || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    value.strip_prefix('+').unwrap_or(value).parse().ok()
}

/// `filter_var($value, FILTER_VALIDATE_URL)`: only the characters `FILTER_SANITIZE_URL` keeps, a
/// scheme, a host unless the scheme is `mailto`, `news` or `file`, and for `http(s)` a valid
/// host name.
pub fn url(value: &str) -> bool {
    const PUNCTUATION: &[u8] = b"$-_.+!*'(),{}|\\^~[]`<>#%\";/?:@&=";
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || PUNCTUATION.contains(&byte))
    {
        return false;
    }

    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    let valid_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte));
    if !valid_scheme {
        return false;
    }

    let authority = rest
        .strip_prefix("//")
        .map(|rest| rest.split(['/', '?', '#']).next().unwrap_or_default());
    let (userinfo, host_port) = match authority {
        Some(authority) => match authority.rsplit_once('@') {
            Some((userinfo, host_port)) => (Some(userinfo), host_port),
            None => (None, authority),
        },
        None => (None, ""),
    };
    let host = match host_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split_once(']').map_or("", |(host, _)| host),
        None => match host_port.rsplit_once(':') {
            Some((host, port)) if port.parse::<u16>().is_ok() || port.is_empty() => host,
            Some(_) => return false,
            None => host_port,
        },
    };

    if host.is_empty() {
        return ["mailto", "news", "file"].contains(&scheme);
    }
    if userinfo.is_some_and(|userinfo| !userinfo_is_valid(userinfo)) {
        return false;
    }
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        return host_port.starts_with('[') || hostname_is_valid(host);
    }
    true
}

/// `_php_filter_validate_domain` with `FILTER_FLAG_HOSTNAME`.
fn hostname_is_valid(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);

    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn userinfo_is_valid(userinfo: &str) -> bool {
    let bytes = userinfo.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'%' {
            let escaped = bytes
                .get(index + 1..index + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit));
            if !escaped {
                return false;
            }
            index += 3;
        } else if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:".contains(&byte) {
            index += 1;
        } else {
            return false;
        }
    }
    true
}

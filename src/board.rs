//! `BoardGate`: the board of EINUNDZWANZIG e.V., recognised by the npub on the account.

use crate::models::User;
use crate::verein::npub_to_hex;

/// `einundzwanzig.board_members`, an allowlist whose order carries no meaning.
pub const MEMBERS: [&str; 7] = [
    "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6",
    "npub1gvqkjccl9urg93svaw60jqkk3ux8r3ycl5t3rlvc9uzjeu0agfuss8x8qy",
    "npub10t8npnmqhpwx9w8k232kess7gqtdlr6kqjemdzf8jnughwqd0gwsez0924",
    "npub1r8343wqpra05l3jnc4jud4xz7vlnyeslf7gfsty7ahpf92rhfmpsmqwym8",
    "npub17fqtu2mgf7zueq2kdusgzwr2lqwhgfl2scjsez77ddag2qx8vxaq3vnr8y",
    "npub1v4lgwjv7qfn3t7qjscpsgz9vqvspf6hecdp2ckgp0dz89uqn5slsgrhw3p",
    "npub14r770s5wrqpm8jmzur5arnm9aum9x0wasaxwczael54xhjggl7ws5lygc6",
];

/// `BoardGate::allows`: the account's npub decodes to the key of a board member. A missing or
/// undecodable npub is never on the board.
pub fn allows(user: &User) -> bool {
    let Some(key) = user.nostr.as_deref().and_then(npub_to_hex) else {
        return false;
    };

    MEMBERS
        .iter()
        .filter_map(|npub| npub_to_hex(npub))
        .any(|member| member == key)
}

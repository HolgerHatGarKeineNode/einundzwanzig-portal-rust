# Login hardening and the move to server-issued k1

Owner decision A1 (2026-12-06): close the weaknesses of the passwordless logins on the server
wherever no released mobile app breaks. This page records what the server enforces now, what
it only logs because a released app may depend on it, and the app release that lets the
remaining gaps close.

## Who builds which signed event

Every Nostr login signs a kind-22242 event with a `challenge` tag. That is exactly the shape of
a NIP-42 relay AUTH, and many clients sign relay AUTHs without asking. A malicious relay can
therefore present a portal challenge (or a k1 it chose) as its own AUTH challenge and receive a
valid login event for it. Whether the server can demand a NIP-42 `relay` tag that names the
portal depends on who builds the event:

| Endpoint | Event built by | Relay tag |
| --- | --- | --- |
| `POST /login/nostr` (browser login, NIP-07 or mill's NIP-46 bunker) | our login page, `resources/js/pages/Auth/Login.tsx` | **required**, must name a portal host |
| `POST /api/mobile/token` (released apps, app-chosen k1) | the app; the launcher page `/auth/mobile/nostr` (`MobileNostrLaunch.tsx`) builds `[["challenge", k1]]` only and hands it to the signer, the app posts the result | logged; refused only with the switch below |
| `POST /api/mobile/nostr/token` (server-issued k1) | the app | logged; refused only with the switch below |
| `GET /auth/mobile/signed/{k1}/{event}` (Amber web fallback) | the signer, for older app builds or the PHP-era page | logged; refused only with the switch below |
| `GET /api/nostr-login-callback` (signer callback) | the signer, for older app builds | logged; refused only with the switch below |

The portal hosts are the ones the `DomainMiddleware` table in `src/localization/domain.rs`
serves (`is_portal_host`), plus the host of `APP_URL`. No separate list is kept.

A browser login without a relay tag comes from a page cached before this change. It is refused
with "Die Anmeldeseite ist veraltet. Bitte lade die Seite neu und melde dich erneut an."
(translated in all nine `lang/*.json`). A relay tag naming any other host gets the usual
`auth.failed` message and a warning in the log.

No released app's event shape is known: the app source is not public, and the PHP app's tests
(`tests/Feature/Auth/MobileAuthTest.php`) and the launcher build events with the `challenge`
tag only. Requiring the tag on the app endpoints would break every released app, so they only
log it for now.

### `MOBILE_TOKEN_REJECT_FOREIGN_RELAY`

| Value | Effect on the four app endpoints |
| --- | --- |
| `false` (default) | An event with a `relay` tag is accepted and logged as a warning `mobile_token_relay_tag` with `endpoint`, `host` (the relay URL's host only), `portal` (bool) and `tags` (the tag names). Signature, pubkey, content and k1 are never logged. An event without a `relay` tag is not logged. |
| `true` | Same log, and an event whose `relay` tag names a non-portal host is refused with the endpoint's usual failure (`400 {"status": "ERROR", "reason": "Signature was NOT VERIFIED"}`, or a redirect to `/auth/mobile` for the signed-page fallback). Events without a `relay` tag, or with a portal host, are still accepted. |

**Set to `true` in production on 2026-12-06** after the owner confirmed the event shape from the
app code: both app sign-ins sign a kind-22242 event with exactly one tag, `["challenge", k1]`.
On `POST /api/mobile/token` the unsigned event is built by the portal's own launch page
(`resources/js/pages/Auth/MobileNostrLaunch.tsx`), the signer (Amber) signs it and the app passes
it on unchanged; on `POST /api/mobile/nostr/token` the shared chat package builds it
(`portal-auth-event.ts`, challenge tag only). A NIP-42 relay AUTH event always names its relay, so
with the switch on a relay can no longer trade a collected AUTH signature for a token. Not
visible in code: whether other clients call `POST /api/mobile/token` with their own template; the
`mobile_token_relay_tag` warning shows any relay host that arrives.

## What a k1 buys

A k1 is spent atomically (`cache::add`, `SET NX` on Redis) at the moment it buys a token or a
session, never on a status poll: `POST /api/mobile/token`, `POST /api/mobile/nostr/token`,
`GET /auth/mobile/signed/...`, `GET /auth/mobile/complete/{k1}` and
`GET /auth/complete-lightning/{k1}`. A second completion, sequential or parallel, gets the
answer of an expired k1. The spent mark lives for 30 days, because an LNURL wallet signature
carries no time and stays valid as long as it exists.

What this does not close, and why the app release below is still needed:

- `POST /api/mobile/token` accepts any fresh k1 the app (or an attacker) chooses. Replay of a
  captured event is closed; an event signed for an attacker's k1 (relay AUTH, phishing) is not,
  until the app moves to server-issued k1 *and* names the portal in a relay tag.
- A server-issued k1 alone does not stop the relay AUTH vector either: anyone can fetch one from
  `GET /api/mobile/nostr/challenge` and present it to a victim's client as a relay challenge.
  Only the `relay` tag binds the event to the portal.
- `GET /auth/mobile/complete/{k1}` is not bound to the session that opened the page: whoever
  knows a k1 its wallet or signer answered can complete it first. This covers more than the
  mobile flow: the route also redeems the k1 of a browser Lightning login, and that k1 is
  visible to anyone who sees the login page's QR code.
- The `relay` tag stops a relay from replaying an AUTH event it collected. It does not stop
  phishing: a malicious website that asks a NIP-07 signer to sign builds the whole event itself,
  so it can name the portal in the relay tag and use a k1 it fetched. That holds for
  `POST /login/nostr` today and stays true after the app release below.
- The LNURL callback accepts any well-formed k1 and records spent ones for 30 days only. A
  callback query string (k1, sig, key) copied from a log or backup can be replayed after the
  30 days, or at any time for a login that was never completed. Rejecting k1s the server did not
  issue would close this, but app-chosen k1s must keep working until the sunset date.
- The spent marks live in the cache. A cache flush or Redis eviction (prod uses
  `REDIS_CACHE_DB=3`) forgets them, which reopens replay of a still-fresh Nostr event (five
  minutes) or of a leaked LNURL signature.

## Rate limits

| Route | Limit | Why |
| --- | --- | --- |
| `GET /api/lnurl-auth-callback` | 10 per minute per client address, own bucket `lnurl-callback` | every new key creates an account; ten a minute is a login every six seconds after a burst, enough for a custodial wallet calling for many users from one address |
| `GET /auth/mobile`, `GET /auth/mobile/nostr`, `GET /api/mobile/nostr/challenge`, the token exchanges and the signer callbacks | 30 per minute (unchanged) | these issue or redeem a k1 |
| `GET /login` | none (unchanged) | its k1 and challenge live only in the visitor's own session and create no server state beyond it |

Throttled responses are `429` with `X-RateLimit-Limit` and `X-RateLimit-Remaining`. The parity
harness cannot trip the new limit: its read corpus excludes the callback
(`tools/parity/exclusions.json`), and every write scenario starts its own NEW server with an
in-memory cache and sends each step from its own source address (`tools/parity/lib/write.py`),
so one address only sees the requests of a single step, far below ten callbacks.

## Transition plan for the apps

**Endpoint shape (already live):**

1. `GET /api/mobile/nostr/challenge` → `200 {"k1": "<64 hex>", "ttl": 300}`. The k1 is stored
   server-side for 300 s.
2. The app signs a kind-22242 event with the tags
   `[["relay", "https://portal.einundzwanzig.space"], ["challenge", "<k1>"]]` (the relay URL is
   the portal's own origin; any portal host listed above is accepted) and empty content.
3. `POST /api/mobile/nostr/token` with `{"k1": "<k1>", "event": {…}, "device_name": "<name>"}` →
   `200 {"token": "<id>|<secret>", "user": {"id": …, "name": …}}`. An unknown, expired or spent
   k1 answers `400 {"status": "ERROR", "reason": "Unknown or expired challenge"}`.

**App release needed:** an app version that (a) fetches its k1 from step 1 instead of choosing
it, and (b) adds the `relay` tag of step 2. Both are required: (a) alone still lets a relay pass
on a server k1, (b) alone still lets an attacker choose the k1. Together they close the relay AUTH
vector, not phishing (see above).

**Server steps after that release:**

1. ~~Set `MOBILE_TOKEN_REJECT_FOREIGN_RELAY=true`~~ done 2026-12-06 (see above).
2. Once the new app version is the minimum supported one, require a portal `relay` tag on
   `POST /api/mobile/nostr/token` as on `POST /login/nostr`.
3. On the sunset date, retire the app-chosen k1 paths: `POST /api/mobile/token`,
   `GET /api/nostr-login-callback`, `GET /auth/mobile/signed/{k1}/{event}`, and the Nostr part
   of `GET /auth/mobile/complete/{k1}`.

**Sunset date for the app-chosen k1 paths:** `<owner to set: YYYY-MM-DD>`

"""Write scenarios for the browser and app sign-in flows and the remaining Livewire forms.

The sign-in flows sign at send time (lib/signed_steps.py): an event is valid for 300 s on both apps, and a
full run is longer. The k1 values the app chooses itself (POST api/mobile/token, the NIP-55 callbacks) are
fixed hex strings below; the ones a server issues (the challenge endpoint, the login pages) are read from
the side's own answer.

NEW mappings name records through the "ctx" sql step of each scenario ({step:ctx:rows.0.<n>}), which reads
the plan context's ids from the clone, so write-new-mapping.json needs no id of the dump.
"""

from __future__ import annotations

from . import signed_steps
from . import write_scenarios as ws

# resources/views/livewire/settings/link-identity.blade.php, MERGE_INTENT (OLD; NEW: the page prop `intent`).
MERGE_INTENT = "einundzwanzig.space: Nostr-Konto mit Portal-Konto verbinden"
MOBILE_DEVICE = "Parity Phone"
K1_TOKEN = "a1" * 32
K1_CALLBACK = "b2" * 32
K1_SIGNED = "c3" * 32
K1_UNKNOWN = "d4" * 32
K1_CHECK = "e5" * 32
K1_RETIRED_FIRST = "f6" * 32
K1_RETIRED_SECOND = "a7" * 32
# A test password for the account deletion, bcrypt cost 10 ($2y$ as PHP writes it); not a credential of anyone.
# OLD 593480a no longer asks it (confirmation word); NEW's form and write-new-mapping.json still send it.
DELETE_PASSWORD = "parity-delete-password"
DELETE_PASSWORD_HASH = "$2y$10$9I5wWLKz3V1g7ytmLLy8B.EgCgf3f0z5cRzWTdtdWBQww5jUUVKWa"
MOBILE_PAGE = "/auth/mobile?device_name=Parity%20Phone"
TABLET_PAGE = "/auth/mobile?device_name=Parity%20Tablet"


def _ctx_step(ctx, *values):
    """An sql step whose rows carry plan-context values for the NEW mapping ({step:ctx:rows.0.<n>})."""
    cols = ", ".join(f"'{v}'::text" if isinstance(v, str) else f"{int(v)}" for v in values)
    return ws._semantic("ctx", "sql", sql="select 1", query=f"select {cols}")


def _browser(sid, who, method, path, status=200, guest=False, form=None, handoff=False, nostr_event=None):
    return ws._semantic(sid, "browser", status, **{"as": who}, method=method, path=path, guest=guest, form=form or {},
                        handoff=handoff, **({"nostr_event": nostr_event} if nostr_event else {}))


def _lw(sid, who, page, component, calls, updates=None, status=200, **extra):
    step = ws._livewire(sid, who, page, component, calls, updates, status)
    step.update(extra)
    return step


def auth_scenarios(ctx):
    owner_event = {"as": "owner", "challenge": "{step:challenge:k1}"}
    token_body = {"k1": "{step:challenge:k1}", "event": "{nostr-event}", "device_name": MOBILE_DEVICE}
    retired_wallet = "lnurl-retired"
    return [
        # The login page's Lightning poll: nothing before the wallet answered, then the completion URL, which
        # signs the browser in. resetAuth issues a new k1, and only that one is polled.
        {"id": "auth:login-lightning", "domain": "auth",
         "covers": ["livewire:auth.login::checkAuth", "livewire:auth.login::resetAuth"],
         "steps": [_lw("poll-early", "lnurl-poll", "/login", "auth.login", [["checkAuth", []]], guest=True,
                       follow_dispatch="lightning-login-ready"),
                   _lw("reset", "lnurl-poll", "/login", "auth.login", [["resetAuth", []]], guest=True),
                   _lw("poll", "lnurl-poll", "/login", "auth.login", [["checkAuth", []]], guest=True,
                       wallet="lnurl-poll", follow_dispatch="lightning-login-ready")],
         "tables": ["users", "blind_indexes", "login_keys"],
         "expect": {"inserted": {"users": 1, "login_keys": 0}, "broadcasts": 0, "webhooks": 0}},
        # requestNostrChallenge replaces the page's challenge; the login signs the new one.
        {"id": "auth:login-request-challenge", "domain": "auth", "covers": ["livewire:auth.login::requestNostrChallenge"],
         "steps": [_lw("request", "owner", "/login", "auth.login", [["requestNostrChallenge", []]], guest=True),
                   _lw("login", "owner", "/login", "auth.login",
                       [["__dispatch", ["nostrLoggedIn", {"signedEvent": "{nostr-event}"}]]], guest=True,
                       nostr_event={"as": "owner"})],
         "tables": [], "expect": {"broadcasts": 0, "webhooks": 0}},
        # The mobile page (guest): a new k1, the wallet answers it, the poll hands over the completion URL,
        # which shows the app's deep link with a token for the device the page was opened for.
        {"id": "auth:mobile-lightning", "domain": "auth",
         "covers": ["livewire:auth.mobile-login::resetAuth", "route:GET|HEAD auth/mobile/complete/{k1}"],
         "steps": [_lw("reset", "mobile-wallet", MOBILE_PAGE, "auth.mobile-login", [["resetAuth", []]], guest=True),
                   _lw("poll", "mobile-wallet", MOBILE_PAGE, "auth.mobile-login", [["checkAuth", []]], guest=True,
                       wallet="mobile-wallet", follow_dispatch="mobile-login-ready", handoff=True)],
         "tables": ["users", "blind_indexes", "login_keys"],
         "expect": {"inserted": {"users": 1, "login_keys": 1, "personal_access_tokens": 1}, "broadcasts": 0,
                    "webhooks": 0}},
        # A signed-in user connects the app (twice: the second confirm finds no device in the session), then
        # switches the account, after which the confirm sends the browser to the login.
        {"id": "auth:mobile-signed-in", "domain": "auth",
         "covers": ["route:POST auth/mobile/confirm", "livewire:auth.mobile-login::switchAccount"],
         "steps": [ws._visit("page", "owner", TABLET_PAGE, status=200),
                   _browser("confirm", "owner", "POST", "/auth/mobile/confirm", handoff=True),
                   _browser("confirm-again", "owner", "POST", "/auth/mobile/confirm", handoff=True),
                   _lw("switch", "owner", TABLET_PAGE, "auth.mobile-login", [["switchAccount", []]]),
                   _browser("confirm-signed-out", "owner", "POST", "/auth/mobile/confirm", status=302)],
         # OLD's logout saves the user (remember token), which re-encrypts its CipherSweet fields.
         "tables": ["users"], "expect": {"inserted": {"personal_access_tokens": 2}, "broadcasts": 0, "webhooks": 0}},
        # The replay-protected app login: a server-issued k1, used once.
        {"id": "auth:mobile-nostr-challenge", "domain": "auth",
         "covers": ["route:GET|HEAD api/mobile/nostr/challenge", "route:POST api/mobile/nostr/token"],
         "steps": [ws._step("challenge", "GET", "/api/mobile/nostr/challenge", auth=None, random_keys=["k1"]),
                   dict(ws._step("token", "POST", "/api/mobile/nostr/token", token_body, auth=None,
                                 random_keys=["token"]), nostr_event=owner_event),
                   dict(ws._step("replay", "POST", "/api/mobile/nostr/token", token_body, auth=None, status=400),
                        nostr_event=owner_event),
                   dict(ws._step("unknown", "POST", "/api/mobile/nostr/token",
                                 {"k1": K1_UNKNOWN, "event": "{nostr-event}"}, auth=None, status=400),
                        nostr_event={"as": "owner", "challenge": K1_UNKNOWN}),
                   # `{}` for `event` is an empty PHP array, which `required` refuses (NEW accepted it until the
                   # P7 fix in mobile_tokens.rs `present()`); with a well-formed k1 the event is the only error.
                   ws._step("invalid", "POST", "/api/mobile/nostr/token", {"k1": "zz", "event": {}}, auth=None,
                            status=422),
                   ws._step("empty-event", "POST", "/api/mobile/nostr/token", {"k1": K1_UNKNOWN, "event": {}},
                            auth=None, status=422),
                   ws._step("challenge-new", "GET", "/api/mobile/nostr/challenge", auth=None, random_keys=["k1"]),
                   dict(ws._step("token-new", "POST", "/api/mobile/nostr/token",
                                 {"k1": "{step:challenge-new:k1}", "event": "{nostr-event}"}, auth=None,
                                 random_keys=["token", "name"]),
                        nostr_event={"as": "mobile-challenge-new", "challenge": "{step:challenge-new:k1}"})],
         "tables": ["users", "blind_indexes"],
         "expect": {"inserted": {"users": 1, "personal_access_tokens": 2}, "broadcasts": 0, "webhooks": 0}},
        # The released app's token exchange: a k1 the app picked, an event signed over it; the same device name
        # again replaces the device's token.
        {"id": "auth:mobile-token", "domain": "auth", "covers": ["route:POST api/mobile/token"],
         "steps": [ws._step("invalid-k1", "POST", "/api/mobile/token", {"k1": "z" * 64, "event": {"kind": 1}}, auth=None,
                            status=400),
                   dict(ws._step("tampered", "POST", "/api/mobile/token", {"k1": K1_TOKEN, "event": "{nostr-event}"},
                                 auth=None, status=400),
                        nostr_event={"as": "owner", "challenge": K1_TOKEN, "tamper": True}),
                   dict(ws._step("token", "POST", "/api/mobile/token",
                                 {"k1": K1_TOKEN, "event": "{nostr-event}", "device_name": MOBILE_DEVICE}, auth=None,
                                 random_keys=["token"]), nostr_event={"as": "owner", "challenge": K1_TOKEN}),
                   dict(ws._step("token-again", "POST", "/api/mobile/token",
                                 {"k1": K1_TOKEN, "event": "{nostr-event}", "device_name": MOBILE_DEVICE}, auth=None,
                                 random_keys=["token"]), nostr_event={"as": "owner", "challenge": K1_TOKEN})],
         "tables": [], "expect": {"inserted": {"personal_access_tokens": 1}, "broadcasts": 0, "webhooks": 0}},
        # NIP-55 signer callbacks (Amber): the JSON one records the k1 for the app's poll, the path one shows the
        # handoff page at once; an unknown k1 or an unreadable event goes back to the mobile page.
        {"id": "auth:mobile-signer-callbacks", "domain": "auth",
         "covers": ["route:GET|HEAD api/nostr-login-callback", "route:GET|HEAD auth/mobile/signed/{payload}",
                    "route:GET|HEAD auth/mobile/complete/{k1}"],
         "steps": [ws._step("callback-invalid-k1", "GET", "/api/nostr-login-callback?k1=xyz", auth=None, status=400),
                   dict(ws._step("callback-tampered", "GET", f"/api/nostr-login-callback?k1={K1_CALLBACK}&event={{nostr-event}}",
                                 auth=None, status=400),
                        nostr_event={"as": "candidate", "challenge": K1_CALLBACK, "tamper": True}),
                   dict(ws._step("callback", "GET", f"/api/nostr-login-callback?k1={K1_CALLBACK}&event={{nostr-event}}",
                                 auth=None), nostr_event={"as": "candidate", "challenge": K1_CALLBACK}),
                   _browser("complete-unknown", None, "GET", f"/auth/mobile/complete/{K1_UNKNOWN}", status=302),
                   _browser("complete-malformed", None, "GET", "/auth/mobile/complete/not-a-k1", status=404),
                   _browser("signed", None, "GET", f"/auth/mobile/signed/{K1_SIGNED}/{{nostr-event}}", handoff=True,
                            nostr_event={"as": "stranger", "challenge": K1_SIGNED}),
                   _browser("signed-unreadable", None, "GET", f"/auth/mobile/signed/{K1_SIGNED}/not-json", status=302),
                   _browser("signed-short", None, "GET", "/auth/mobile/signed/abc", status=302)],
         "tables": ["login_keys"],
         "expect": {"inserted": {"login_keys": 2, "personal_access_tokens": 1}, "broadcasts": 0, "webhooks": 0}},
        # The login page's error poll: nothing without a k1 or within five minutes, "expired" after; a k1 whose
        # wallet belongs to a retired Lightning account answers the migration hint once.
        {"id": "auth:check-auth-error", "domain": "auth", "covers": ["route:POST api/check-auth-error"],
         "steps": [ws._step("no-k1", "POST", "/api/check-auth-error", {}, auth=None),
                   ws._step("fresh", "POST", "/api/check-auth-error", {"k1": K1_CHECK, "elapsed_seconds": 10}, auth=None),
                   ws._step("expired", "POST", "/api/check-auth-error", {"k1": K1_CHECK, "elapsed_seconds": 300},
                            auth=None),
                   ws._step("wallet", "GET", "/api/lnurl-auth-callback?"
                            + signed_steps.wallet_query(retired_wallet, K1_RETIRED_FIRST), auth=None),
                   ws._step("known", "POST", "/api/check-auth-error", {"k1": K1_RETIRED_FIRST, "elapsed_seconds": 300},
                            auth=None),
                   # the wallet's account is the newest user of the clone (the callback just created it)
                   ws._semantic("retire", "sql", sql="update users set lightning_retired_at = '2026-01-02 00:00:00' "
                                                     "where id = (select max(id) from users)"),
                   ws._step("wallet-retired", "GET", "/api/lnurl-auth-callback?"
                            + signed_steps.wallet_query(retired_wallet, K1_RETIRED_SECOND), auth=None, status=400),
                   ws._step("retired", "POST", "/api/check-auth-error", {"k1": K1_RETIRED_SECOND}, auth=None),
                   ws._step("retired-again", "POST", "/api/check-auth-error", {"k1": K1_RETIRED_SECOND}, auth=None)],
         "tables": ["users", "blind_indexes", "login_keys"],
         "expect": {"inserted": {"users": 1, "login_keys": 1}, "broadcasts": 0, "webhooks": 0}},
        # Logging out: the form post and the verification page's button; either way the next page wants a login.
        # NEW has no verification page (no mail transport, console decision 2026-12-03), so the button maps to
        # NEW's logout.
        {"id": "auth:logout", "domain": "auth",
         "covers": ["route:POST logout", "livewire:auth.verify-email::logout"],
         "steps": [_browser("logout", "owner", "POST", "/logout", status=302),
                   ws._visit("after-logout", "owner", f"/de/dashboard"),
                   _lw("verify-page-logout", "stranger", "/verify-email", "auth.verify-email", [["logout", []]]),
                   ws._visit("after-verify-page-logout", "stranger", "/de/dashboard")],
         "tables": ["users"], "expect": {"broadcasts": 0, "webhooks": 0}},
    ]


# OLD 593480a (667caec) purges an account's credentials when it is deleted (app/Models/User.php booted():
# tokens(), the refresh tokens of its access tokens, then ACCOUNT_ONLY_TABLES by user_id). One row per table
# for the deleted candidate, so each purge has something to delete; none of these tables has a foreign key.
PURGED_TABLES = ["personal_access_tokens", "oauth_access_tokens", "oauth_refresh_tokens", "oauth_auth_codes",
                 "oauth_device_codes", "login_keys", "user_badges"]
PURGE_CLIENT = "00000000-0000-4000-8000-0000000000aa"


def purge_seed_sql(user_id):
    access = "parity-purge-access-token"
    return "; ".join([
        "insert into personal_access_tokens (tokenable_type, tokenable_id, name, token, abilities, created_at, updated_at) "
        f"values ('App\\Models\\User', {user_id}, 'parity-purge', '{'5' * 64}', '[\"*\"]', now(), now())",
        "insert into oauth_access_tokens (id, user_id, client_id, name, scopes, revoked, created_at, updated_at, expires_at) "
        f"values ('{access}', {user_id}, '{PURGE_CLIENT}', 'parity-purge', '[]', false, now(), now(), now() + interval '1 day')",
        "insert into oauth_refresh_tokens (id, access_token_id, revoked, expires_at) "
        f"values ('parity-purge-refresh-token', '{access}', false, now() + interval '1 day')",
        "insert into oauth_auth_codes (id, user_id, client_id, scopes, revoked, expires_at) "
        f"values ('parity-purge-auth-code', {user_id}, '{PURGE_CLIENT}', '[]', false, now() + interval '1 day')",
        "insert into oauth_device_codes (id, user_id, client_id, user_code, scopes, revoked, expires_at) "
        f"values ('parity-purge-device-code', {user_id}, '{PURGE_CLIENT}', 'PARITYPG', '[]', false, "
        "now() + interval '1 day')",
        f"insert into login_keys (k1, user_id, created_at, updated_at) values ('parity-purge-k1', {user_id}, now(), now())",
        f"insert into user_badges (user_id, badge_id, created_at, updated_at) values ({user_id}, 1, now(), now())",
    ])


def settings_scenarios(ctx):
    profile = "/de/settings/profile"
    link = "/de/settings/link-identity"
    prove = [["proveNostr", ["{nostr-event}"]]]
    out = [
        # The profile page's forms as the owner, who leads a meetup (so the privacy hint is shown). The
        # timezone chooser is the profile's (withRedirect false), not the sidebar's.
        {"id": "settings:livewire-profile-page", "domain": "settings",
         "covers": ["livewire:settings.profile::updateProfileInformation", "livewire:timezone.chooser::updatedSelectedTimezone",
                    "livewire:meetup-privacy-hint-banner::dismiss"],
         "steps": [_lw("name-missing", "owner", profile, "settings.profile", [["updateProfileInformation", []]],
                       {"name": ""}, status=422),
                   _lw("name", "owner", profile, "settings.profile", [["updateProfileInformation", []]],
                       {"name": "Parity Profilname"}),
                   _lw("timezone", "owner", profile, "timezone.chooser", [], {"selectedTimezone": "America/New_York"},
                       component_data={"withRedirect": False}),
                   # OLD renders the banner only in components.layouts.app, which link-identity alone uses.
                   _lw("dismiss-hint", "owner", link, "meetup-privacy-hint-banner", [["dismiss", []]]),
                   # OLD 593480a (c867e15) removed the password page: /{country}/settings/password falls through
                   # to the GET-only fallback route, for a guest and a signed-in user alike; a PUT finds no verb.
                   _browser("password-page-guest", None, "GET", "/de/settings/password", status=404),
                   _browser("password-page", "owner", "GET", "/de/settings/password", status=404),
                   _browser("password-update", "owner", "PUT", "/de/settings/password", status=405,
                            form={"current_password": "parity-old-password", "password": "parity-new-password-1",
                                  "password_confirmation": "parity-new-password-1"})],
         "tables": ["users", "blind_indexes"], "expect": {"broadcasts": "min:0", "webhooks": 0}},
        {"id": "settings:livewire-delete-user", "domain": "settings", "covers": ["livewire:settings.delete-user-form::deleteUser"],
         "steps": [ws._semantic("password", "sql",
                                sql=f"update users set password = '{DELETE_PASSWORD_HASH}' where id = {ctx['candidate']}"),
                   ws._semantic("credentials", "sql", sql=purge_seed_sql(ctx["candidate"])),
                   # OLD 593480a (issue #150): every account confirms by typing the confirmation word (DELETE or its
                   # translation, trimmed, any case), no password. NEW's mapping still sends the password (P7b).
                   _lw("wrong-word", "candidate", profile, "settings.delete-user-form", [["deleteUser", []]],
                       {"confirmation": "DELET"}, status=422),
                   _lw("delete", "candidate", profile, "settings.delete-user-form", [["deleteUser", []]],
                       {"confirmation": " delete "}),
                   ws._visit("after-delete", "candidate", "/de/dashboard")],
         # Deleting the candidate clears created_by of what it created (ON DELETE SET NULL). Its Nostr login
         # queued FetchNostrProfileJob, which the drain runs after the account is gone: OLD's SerializesModels
         # restore throws, NEW's job finds no user and returns.
         # inserted 0 in every purged table: OLD deleted the seeded row with the account.
         "tables": ["users", "blind_indexes", "cities", "course_events", "courses", "lecturers", *PURGED_TABLES],
         "expect": {"broadcasts": "min:0", "webhooks": "min:0", "inserted": {t: 0 for t in PURGED_TABLES},
                    "failed_jobs": [["App\\Jobs\\FetchNostrProfileJob", "default",
                                     "Illuminate\\Database\\Eloquent\\ModelNotFoundException"]]}},
        # A Lightning account proves a Nostr key no account has: the wrong intent and the missing backup
        # acknowledgement are refused, then the key is added and Lightning retired.
        {"id": "settings:livewire-link-identity", "domain": "settings",
         "covers": ["livewire:settings.link-identity::proveNostr", "livewire:settings.link-identity::confirmMerge"],
         "steps": [ws._login("login", "lnurl", "link-lnurl"),
                   _lw("wrong-intent", "link-lnurl", link, "settings.link-identity", prove, status=422,
                       nostr_event={"as": "link-key", "content": ""},
                       old_html_errors={"nostr": "Die Signatur passt nicht zu dieser Aktion."}),
                   _lw("prove", "link-lnurl", link, "settings.link-identity", prove,
                       nostr_event={"as": "link-key", "content": MERGE_INTENT}),
                   _lw("unacknowledged", "link-lnurl", link, "settings.link-identity", [["confirmMerge", []]],
                       {"acknowledgedBackup": False}, status=422),
                   _lw("confirm", "link-lnurl", link, "settings.link-identity", [["confirmMerge", []]],
                       {"acknowledgedBackup": True})],
         "tables": ["users", "blind_indexes", "login_keys"],
         "expect": {"inserted": {"users": 1}, "broadcasts": "min:0", "webhooks": "min:0"}},
        # The key belongs to an existing account (the candidate): that account is merged into the Lightning one.
        {"id": "settings:livewire-link-identity-merge", "domain": "settings",
         "covers": ["livewire:settings.link-identity::proveNostr", "livewire:settings.link-identity::confirmMerge"],
         "steps": [ws._login("login", "lnurl", "merge-lnurl"),
                   _lw("prove", "merge-lnurl", link, "settings.link-identity", prove,
                       nostr_event={"as": "candidate", "content": MERGE_INTENT}),
                   _lw("confirm", "merge-lnurl", link, "settings.link-identity", [["confirmMerge", []]],
                       {"acknowledgedBackup": True})],
         # MergeUserAccounts repoints the candidate's created_by rows and writes its audit row.
         "tables": ["users", "blind_indexes", "login_keys", "cities", "course_events", "courses", "lecturers",
                    "merge_audits"],
         "expect": {"inserted": {"users": 1}, "broadcasts": "min:0", "webhooks": "min:0"}},
    ]
    return out


def webhook_scenarios(ctx):
    page = "/de/settings/webhooks"
    hook = "/api/webhook-subscriptions"
    sink = "https://203.0.113.10:8443"
    comp = "settings.webhooks"
    return [
        {"id": "webhooks:livewire-settings", "domain": "webhooks",
         "covers": ["livewire:settings.webhooks::createSubscription", "livewire:settings.webhooks::save",
                    "livewire:settings.webhooks::toggleActive", "livewire:settings.webhooks::deleteSubscription"],
         "steps": [ws._step("store-a", "POST", hook, {"url": f"{sink}/parity-a", "resources": ["meetup"]}, auth="stranger",
                            status=201, random_keys=["secret"]),
                   ws._step("store-b", "POST", hook, {"url": f"{sink}/parity-b", "resources": ["meetup"]}, auth="stranger",
                            status=201, random_keys=["secret"]),
                   _lw("create-private-url", "stranger", page, comp, [["createSubscription", []]],
                       {"url": "https://127.0.0.1/hook", "resources": ["meetup"]}, status=422),
                   _lw("create", "stranger", page, comp, [["createSubscription", []]],
                       {"url": f"{sink}/parity-livewire", "resources": ["meetup-event"], "revealSecret": True}),
                   _lw("edit-foreign", "owner", page, comp, [["edit", ["{step:store-a:data.id}"]]], status=404),
                   _lw("edit-open", "stranger", page, comp, [["edit", ["{step:store-a:data.id}"]]]),
                   _lw("save-insecure", "stranger", page, comp, [["save", []]],
                       {"editUrl": "http://example.org/hook", "editResources": ["meetup"]}, status=422),
                   _lw("save", "stranger", page, comp, [["save", []]],
                       {"editUrl": f"{sink}/parity-a2", "editResources": ["meetup", "meetup-event"],
                        "editRevealSecret": True}),
                   _lw("toggle", "stranger", page, comp, [["toggleActive", ["{step:store-a:data.id}"]]]),
                   _lw("delete", "stranger", page, comp, [["deleteSubscription", ["{step:store-b:data.id}"]]])],
         "tables": [], "expect": {"inserted": {"webhook_subscriptions": 2}, "broadcasts": 0, "webhooks": 0}},
    ]


def tag_scenarios(ctx):
    if not ctx.get("tag_editor_npub"):
        return []
    page = "/de/tags/moderation"
    comp = "tags.moderation"
    stamp = ws.FIXTURE_TIMESTAMP
    who = ctx["stranger"]

    def tag(name, approved, featured, order):
        slug = name.lower().replace(" ", "-")
        approved_at = f"'{stamp}'" if approved else "null"
        names = '{"de":"%s"}' % name
        slugs = '{"de":"%s"}' % slug
        return (f"('{names}', '{slugs}', 'meetup_event', {order}, 'tag', '{stamp}', '{stamp}', "
                f"{'true' if featured else 'false'}, {approved_at}, {who})")

    rows = ", ".join([tag("Parity Offen A", False, False, "null"), tag("Parity Offen B", False, False, "null"),
                      tag("Parity Empfohlen C", True, False, "null"), tag("Parity Empfohlen D", True, True, 1000001),
                      tag("Parity Empfohlen E", True, True, 1000002)])
    seed = ws._semantic("seed", "sql",
                        sql="insert into tags (name, slug, type, order_column, icon, created_at, updated_at, featured, "
                            f"approved_at, created_by) values {rows}",
                        query="select id from tags where name->>'de' like 'Parity % _' and created_by = "
                              f"{who} order by right(name->>'de', 1)")
    a, b, c = "{step:seed:rows.0.0}", "{step:seed:rows.1.0}", "{step:seed:rows.2.0}"
    editor = f"UPDATE users SET nostr = '{ctx['tag_editor_npub']}' WHERE id = {ctx['board']};"
    return [
        {"id": "tags:livewire-moderation", "domain": "tags",
         "covers": ["livewire:tags.moderation::approve", "livewire:tags.moderation::reject", "livewire:tags.moderation::save",
                    "livewire:tags.moderation::updatedFeatured", "livewire:tags.moderation::reorder",
                    "livewire:tags.moderation::moveUp", "livewire:tags.moderation::moveDown"],
         "steps": [_lw("not-editor", "owner", page, comp, [["approve", [0]]], status=403),
                   ws._login("editor-login", "nostr", "board"),
                   ws._semantic("grant-editor", "sql", sql=editor),
                   seed,
                   _lw("approve", "board", page, comp, [["approve", [a]]]),
                   _lw("reject", "board", page, comp, [["reject", [b]]]),
                   _lw("edit-open", "board", page, comp, [["edit", [a]]]),
                   _lw("save-unknown-icon", "board", page, comp, [["save", []]], {"editIcon": "nope"}, status=422),
                   _lw("save", "board", page, comp, [["save", []]],
                       {"editIcon": "bolt", "editDescription": " Parity Beschreibung ",
                        "editNames": {"de": " Parity  Tag A ", "en": "Parity Tag A"}}),
                   # OLD 593480a (fc1e2db): the description goes to editLocale, one of the tag locales; a value
                   # outside them is reset to the request's locale (de), not kept at the previous one (cs). Livewire
                   # runs updated hooks after all updates of a request, so the switch, whose hook refills the
                   # description from the tag, is a request of its own, as in the browser.
                   _lw("edit-open-cs", "board", page, comp, [["edit", [a]]]),
                   _lw("switch-cs", "board", page, comp, [], {"editLocale": "cs"}),
                   _lw("save-cs", "board", page, comp, [["save", []]], {"editDescription": "Parity popis"}),
                   _lw("edit-open-xx", "board", page, comp, [["edit", [a]]]),
                   _lw("save-xx", "board", page, comp, [["save", []]],
                       {"editLocale": "xx", "editDescription": " Parity Beschreibung neu "}),
                   _lw("feature", "board", page, comp, [], {f"featured.{c}": True}),
                   _lw("reorder-first", "board", page, comp, [["reorder", [c, 0]]]),
                   _lw("move-down", "board", page, comp, [["moveDown", [c]]]),
                   _lw("move-up", "board", page, comp, [["moveUp", [c]]]),
                   _lw("unfeature", "board", page, comp, [], {f"featured.{c}": False})],
         "tables": ["users", "tags"], "expect": {"inserted": {"tags": 4}, "broadcasts": "min:0", "webhooks": 0}},
    ]


def meetup_scenarios(ctx):
    m, slug = ctx["meetup"], ctx["meetup_slug"]
    edit = "/de/meetup-edit/{step:store:data.id}"
    community = {"community": "einundzwanzig"}
    first_slug = "parity-slug-meetup"  # what OLD derives from the name "Parity Slug Meetup"
    event_form = {"startDate": "2030-05-06", "startTime": "19:00", "endTime": "21:30", "title": "Parity Livewire Termin",
                  "location": "Parity Hall", "description": "Created by the parity harness (Livewire).", "seriesMode": False,
                  "tagIds": [ctx["event_tag"]] if ctx.get("event_tag") else []}
    event_body = {"meetup_id": m, "start": ws.JSON_FUTURE_START, "end": ws.JSON_FUTURE_END, "title": "Parity Livewire",
                  "location": "Parity Hall", "description": "Created by the parity harness."}
    create = f"/de/meetup/{m}/events/create"
    edit_event = f"/de/meetup/{m}/events/{{step:store:data.id}}/edit"
    comp = "meetups.create-edit-events"
    return [
        {"id": "meetups:livewire-create", "domain": "meetups", "covers": ["livewire:meetups.create::createMeetup"],
         "steps": [_ctx_step(ctx, ctx["city"]),
                   _lw("missing-community", "stranger", "/de/meetup-create", "meetups.create", [["createMeetup", []]],
                       {"name": "Parity Livewire Meetup", "city_id": ctx["city"]}, status=422),
                   _lw("create", "stranger", "/de/meetup-create", "meetups.create", [["createMeetup", []]],
                       {"name": "Parity Livewire Meetup", "city_id": ctx["city"], "intro": "Parity intro.", **community})],
         "tables": ["meetups", "meetup_user"],
         "expect": {"inserted": {"meetups": 1}, "broadcasts": "min:1", "webhooks": "min:0"}},
        # The stranger's own meetup (from the API): its form, then the leader list.
        {"id": "meetups:livewire-edit", "domain": "meetups",
         "covers": ["livewire:meetups.edit::updateMeetup", "livewire:meetups.edit::addLeader",
                    "livewire:meetups.edit::removeLeader"],
         "steps": [_ctx_step(ctx, ctx["stranger"], ctx["candidate"]),
                   ws._step("store", "POST", "/api/meetup", {"name": "Parity Livewire Edit Meetup", "city_id": ctx["city"]},
                            auth="stranger", status=201),
                   _lw("edit-forbidden", "owner", edit, "meetups.edit", [["updateMeetup", []]], status=403),
                   _lw("invalid-webpage", "stranger", edit, "meetups.edit", [["updateMeetup", []]],
                       {"webpage": "kein link", **community}, status=422),
                   _lw("update", "stranger", edit, "meetups.edit", [["updateMeetup", []]],
                       {"webpage": "https://example.org/parity-livewire", "intro": "Parity intro, edited.", **community}),
                   _lw("leader-invalid", "stranger", edit, "meetups.edit", [["addLeader", []]],
                       {"leaderNpub": "npub1notanpub"}, status=422),
                   _lw("leader", "stranger", edit, "meetups.edit", [["addLeader", []]],
                       {"leaderNpub": ws.test_npub("candidate")}),
                   _lw("remove-creator", "stranger", edit, "meetups.edit", [["removeLeader", [ctx["stranger"]]]], status=403),
                   _lw("remove", "stranger", edit, "meetups.edit", [["removeLeader", [ctx["candidate"]]]])],
         "tables": ["meetups", "meetup_user"],
         "expect": {"inserted": {"meetups": 1}, "broadcasts": "min:2", "webhooks": "min:0"}},
        # OLD 593480a (issue #167): the slug is editable in the edit form. updatedSlug slugifies what is typed,
        # UniqueMeetupSlug refuses the reserved word and another meetup's slug, and the slug given up keeps
        # redirecting (meetup_slug_redirects, written by the Meetup::updating hook). Taking it back makes it live
        # again and retires the other one.
        {"id": "meetups:livewire-edit-slug", "domain": "meetups",
         "covers": ["livewire:meetups.edit::updateMeetup", "route:POST api/my-meetups/{meetup:slug}"],
         "steps": [ws._step("store", "POST", "/api/meetup", {"name": "Parity Slug Meetup", "city_id": ctx["city"]},
                            auth="stranger", status=201),
                   _lw("slug-reserved", "stranger", edit, "meetups.edit", [["updateMeetup", []]],
                       {"slug": "meetup-events", **community}, status=422),
                   _lw("slug-taken", "stranger", edit, "meetups.edit", [["updateMeetup", []]],
                       {"slug": slug, **community}, status=422),
                   _lw("rename", "stranger", edit, "meetups.edit", [["updateMeetup", []]],
                       {"slug": "Parity Neue Adresse!", **community}),
                   # BTC Map keeps the first slug as the id (stableSlug), if the city passes its production filter.
                   ws._step("btc-map", "GET", "/api/btc-map-communities", auth=None),
                   ws._visit("old-slug", "stranger", f"/de/meetup/{first_slug}", status=301),
                   ws._visit("old-slug-query", "stranger", f"/de/meetup/{first_slug}?ref=parity", status=301),
                   ws._step("add-by-old-slug", "POST", f"/api/my-meetups/{first_slug}", auth="revoker", status=201),
                   _lw("take-back", "stranger", edit, "meetups.edit", [["updateMeetup", []]],
                       {"slug": first_slug, **community}),
                   ws._visit("new-slug-retired", "stranger", "/de/meetup/parity-neue-adresse", status=301)],
         "tables": ["meetups", "meetup_user", "meetup_slug_redirects"],
         "expect": {"inserted": {"meetups": 1, "meetup_slug_redirects": 1}, "broadcasts": "min:2", "webhooks": "min:0"}},
        {"id": "meetup-events:livewire-save", "domain": "meetup-events", "covers": ["livewire:meetups.create-edit-events::save"],
         "steps": [_ctx_step(ctx, m, slug, ctx["event"]),
                   _lw("create-forbidden", "stranger", create, comp, [["save", []]], event_form, status=403),
                   _lw("missing-description", "owner", create, comp, [["save", []]], {**event_form, "description": ""},
                       status=422),
                   _lw("create", "owner", create, comp, [["save", []]], event_form),
                   _lw("edit", "owner", f"/de/meetup/{m}/events/{ctx['event']}/edit", comp, [["save", []]],
                       {"title": "Parity Livewire umbenannt", "description": "Updated by the parity harness (Livewire)."})],
         "tables": ["meetup_events", "meetups", "taggables"],
         "expect": {"inserted": {"meetup_events": 1}, "broadcasts": "min:2", "webhooks": "min:2"}},
        {"id": "meetup-events:livewire-cancel-delete", "domain": "meetup-events",
         "covers": ["livewire:meetups.create-edit-events::cancel", "livewire:meetups.create-edit-events::uncancel",
                    "livewire:meetups.create-edit-events::delete"],
         "steps": [_ctx_step(ctx, m, slug),
                   ws._step("store", "POST", "/api/meetup-events", event_body, status=201),
                   _lw("cancel", "owner", edit_event, comp, [["cancel", []]]),
                   _lw("cancel-again", "owner", edit_event, comp, [["cancel", []]]),
                   _lw("uncancel", "owner", edit_event, comp, [["uncancel", []]]),
                   _lw("delete-forbidden", "stranger", edit_event, comp, [["delete", []]], status=403),
                   _lw("delete", "owner", edit_event, comp, [["delete", []]])],
         "tables": ["meetup_events", "meetups", "taggables"],
         "expect": {"inserted": {"meetup_events": 0}, "broadcasts": "min:4", "webhooks": "min:4"}},
        {"id": "meetup-events:livewire-landingpage-delete", "domain": "meetup-events",
         "covers": ["livewire:meetups.landingpage::deleteEvent"],
         "steps": [_ctx_step(ctx, m, slug),
                   ws._step("store", "POST", "/api/meetup-events", event_body, status=201),
                   _lw("delete", "owner", f"/de/meetup/{slug}", "meetups.landingpage",
                       [["deleteEvent", ["{step:store:data.id}"]]])],
         "tables": ["meetup_events", "meetups", "taggables"],
         "expect": {"inserted": {"meetup_events": 0}, "broadcasts": "min:2", "webhooks": "min:2"}},
    ]


def scenarios(ctx):
    return (auth_scenarios(ctx) + settings_scenarios(ctx) + webhook_scenarios(ctx) + tag_scenarios(ctx)
            + meetup_scenarios(ctx))

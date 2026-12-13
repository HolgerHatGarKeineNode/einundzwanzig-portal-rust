# Deviations from the PHP portal

Until owner decision B1 (2026-12-06) the parity harness (`tools/parity`) compared this app (NEW)
against the PHP portal (OLD, `einundzwanzig-portal`, prod master 593480a) on two clones of the same
production dump. Every difference the owner or the console approved sat in
`tools/parity/accepted.json` as a pinned entry. B1 retired the PHP side: the harness now compares a
pinned reference bundle of this app against the candidate, and `accepted.json` starts empty again.

This file keeps what the retired entries recorded: where this app answers differently from the PHP
portal, why, who approved it and when. "Console" means the coordinating session that approved a
deviation within an owner mandate; "owner" means the owner decided it. Behaviour that was identical on
both sides is not listed: the last OLD-vs-NEW runs before the retirement passed with these deviations
and no others (read: differences=0, write: every scenario equal).

## Framework web stack

- **Session cookies** (owner and console, 2026-12-02). The PHP portal set `Expires` and `Max-Age`; this
  app sets only `Max-Age`, with the attributes in another order. Names, `Path`, `SameSite`, `HttpOnly` and
  the `Max-Age` value are the same. The decision covered every web response of the read corpus (ICS
  feeds, images, legacy redirects, error pages, the fallback route, flag 404s, the dashboard redirect).
- **Security and Inertia headers** (owner and console, 2026-12-02). This app adds `Vary: X-Inertia`,
  `X-Content-Type-Options: nosniff` and `X-Frame-Options: SAMEORIGIN` to every web response; the PHP
  portal sent none of them. The security headers are an improvement.
- **The same for the OAuth web routes** (console, 2026-12-03, an extension of the 2026-12-02 decision,
  not approved by the owner): a guest on `GET oauth/authorize` and on `POST oauth/token/refresh` gets the
  cookie form and the headers above.
- **Health route** (owner and console, 2026-12-02). `/up` answers before the middleware stack
  (laravel-rust docs/routing.md, "the health route"), so it sends no `Cache-Control`, where the PHP
  portal's web middleware sent `no-cache, private`. laravel-rust 0.2.0 later dropped the route; `/up`
  now reaches the fallback route.
- **Input trimming** (console, 2026-12-03). The framework's TrimStrings trims form input, so a course
  date saved with the location `" Parity Annex "` stores `"Parity Annex"` (row, `api_changes` payload and
  broadcast). Kept.

## Static files

- **`vendor/blade-flags/*`** (owner and console, 2026-12-02). This app serves `public/` itself and sends
  `Accept-Ranges`, `ETag` and `Last-Modified`; the PHP portal under `php artisan serve` sent none of
  them. In production nginx served these files with its own validators.
- **`robots.txt`, `img/einundzwanzig.png`, `bitfest/*`** (console, 2026-12-05, after measuring live
  prod nginx the same day). The same three headers; `text/plain` and `text/html` without the
  `; charset=UTF-8` the PHP server appended; the deck's JavaScript as `text/javascript` (RFC 9239)
  instead of `application/javascript`. In production nginx proxies these to this app and adds
  `charset=utf-8` (`site.conf.rust`: `charset utf-8;`), so users get prod's headers; the difference
  existed only against the PHP server the harness ran.

## Native web behaviour (owner decision B1, P9 WP3)

Owner decision B1 (2026-12-06) allows small visible changes in redirects, error pages and cache
headers on the web, provided the API stays as it is until API v3. P9 WP3 replaced these web shims
with the framework's behaviour. The API keeps its own (`docs/bridges.toml`, `deferred`).

- **Redirects without a body.** A web redirect is the framework's `Redirect`, with no body and no
  `Content-Type`. The PHP portal sent Symfony's HTML redirect page (`text/html; charset=utf-8`, a meta
  refresh). Status and `Location` are unchanged, and every target still passes the same-site guard
  (`redirect::stays_on_site`), which answers a target off this site with a `500`. This includes the
  guest redirect from the browser's `GET oauth/authorize` page to the login page. The JSON `401` that
  an OAuth client gets there is unchanged.
- **The way back without a referer.** `Redirect::back` with neither a `Referer` nor a previous page,
  validation's redirect included, goes to `{origin}/`: the scheme and host the request came to, with
  a slash. The PHP portal sent `url('/')`, which is the forced `https` of production without the
  slash. Behind nginx, which sets `X-Forwarded-Proto`, the browser gets `https://…/`.
- **Other methods on unknown web paths.** The web fallback takes every method, as the framework's
  router does. A `POST`/`PUT`/`PATCH`/`DELETE` passes the CSRF check first: cross-site or without a
  token it gets `419`, otherwise it gets `404`. `OPTIONS` gets `404`. The PHP portal answered `405` with
  `Allow: GET, HEAD`, and `OPTIONS` with `200`. The `419` keeps `Cache-Control: no-cache, private`.
  Unknown `/api/…` paths keep the `405`.
- **Write parity calibration.** The write scenario `settings:livewire-profile-page` sends
  `PUT /de/settings/password`, a path this app does not route. Since the promotion to 3139bbd the
  reference answers it with the `404` above, so the scenario expects `404`. It expected the PHP
  portal's `405` until P9 WP4 corrected it (owner decision B1, 2026-12-06).
- **A `%2F` in the country segment.** It is no longer refused before the route's own middleware. The
  country binder (`known_country`) answers `404` for any code that no country carries, and no code
  holds a slash. One visible change: a guest on a signed-in page with such a segment
  (`/de%2Fx/settings/profile`) is first sent to the login page, as on any other signed-in page with an
  unknown country, where the PHP portal answered `404`.
- **Missing records on web pages.** An unknown meetup page, a course date link to another course's
  date, a date of another meetup or course in the date edit forms, and the calendar feed of an
  unknown meetup answer the framework's `ModelNotFound`. A JSON client reads "No query results for model
  `Meetup` with the key `x`." instead of Eloquent's "No query results for model [App\Models\Meetup] x".
  The status stays `404`. The API keeps Eloquent's message.
- **Kept on purpose.** `Cache-Control: no-cache, private` on web responses without a header of their
  own stays. `CacheHeaders` covers only successful `GET`s, and an error page carries the signed-in
  user's shared props, while a `404` is heuristically cacheable. Guests keep `redirect()->guest()`: a
  refused form post remembers the page it came from, which the native `Authenticate` does not.

## laravel-rust 0.3.0 (owner decision 2026-12-13, P9)

The owner adopted the framework's new behaviour instead of keeping the old answers with new bridges
(panel, 2026-12-13, „1": "Upgrade mit dem P10-Loop zu Ende führen und das Framework-Verhalten nativ
annehmen"). This includes the one API change below, ahead of API v3.

- **CSRF refusal is `403`.** A state-changing web request that fails the CSRF check gets `403` with
  `X-CSRF-Error: token-mismatch` and the message `CSRF token mismatch.`, where it got `419 Page
  Expired`. The error page still reads "Page Expired" (`resources/js/layouts/error-shell.tsx`).
  The framework also dropped its `419 Page Expired` reason phrase, so `GET /error/419` keeps its
  status and page text but its `<title>` reads "Error" instead of "Page Expired".
- **Unknown paths take only `GET` and `HEAD`.** Any other method on an unknown path gets a `404`
  before the middleware runs, so a forged form to a missing page is a `404`, not a CSRF refusal. On
  the web that was the CSRF `419` or a `404`; under `/api` it was PHP's `405` with `Allow: GET, HEAD`
  and "The POST method is not supported for route …", and `OPTIONS` got a `200`. The bridge
  `api-fallback-methods` is gone.
- **A wrong method on an API route is a JSON `405`.** For example `POST /api/version`, a `GET` route,
  answers `{"message":"Method Not Allowed"}` where it answered an HTML page. The API fallback keeps
  `{"message": ""}` for an unknown path on `GET` and `HEAD` (API v3, owner decision B1).
- **No `DETAIL` or `HINT` in database errors.** The framework's `ServerError` carries the message and
  SQLSTATE but not Postgres' detail and hint, so the error text of the MCP `super-admin-*` write tools
  loses its `DETAIL:` and `HINT:` lines (for example the key of a unique violation).

## Native data shapes (owner decision B1, P9 WP4)

P9 WP4 replaced shims that only reproduced PHP quirks in the shape of stored and served data. The
API keeps its shape, field names, formats, status codes and messages; where these rules apply, only
the values change.

- **Monthly series at the month's end.** A new monthly, custom or yearly series counts each
  occurrence from its first one. A month without the start's day takes its last day, and the next
  month returns to the start's day: January 31st → February 28th (29th in a leap year) → March 31st →
  April 30th. A yearly series from February 29th falls on February 28th and returns to the 29th in leap
  years. Carbon overflowed into the next month (January 31st → March 3rd) and stayed on that day. This
  applies to series created from now on (`POST /api/meetup-events` with `recurrence_type`, the series
  form), and to the series form's default end date (six months ahead). Stored events are not
  rewritten.
- **Labels on one line.** Names, titles, locations and lecturer subtitles are squished on every save
  with the framework's `squish()`: every run of whitespace, line breaks included, becomes one space,
  and the ends are trimmed. The PHP portal kept line breaks inside a label. This covers the API, the
  web forms, the super-admin MCP tools and the Nostr publish commands, which save the text normalised
  as the model does. Descriptions and intros keep their line breaks. Stored rows are not rewritten; a
  stored label with a line break becomes one line the next time its record is saved. The meetup name
  uniqueness check compares the squished name.
- **Slugs unchanged.** A new meetup's or lecturer's slug is still made from the name as the PHP portal
  normalised it, so the same input gets the same slug, also where the squished name differs (a Hangul
  filler U+3164, which `squish()` treats as a space, or a name longer than 250 bytes whose line breaks
  moved the cut). Stored slugs are never regenerated.
- **iCalendar offsets and zones.** `TZOFFSETFROM`/`TZOFFSETTO` are exact: Newfoundland's -03:30 and
  -02:30 read `-0330` and `-0230`, where the PHP portal floored the hours to `-0430` and `-0330`. The
  feed writes a VTIMEZONE only for the `TZID` its dates reference: none for `timezone=UTC`, and no
  longer an unreferenced `TZID:UTC` component beside the feed's own zone (DTSTAMP is in UTC with `Z`).
  A local time that the autumn change repeats means its first pass (RFC 5545 3.3.5), so a date in the
  second pass is written in UTC with `Z`. UIDs stay `meetup-event-{id}@einundzwanzig.space`.
- **Kept.** `/api/meetup-events/{date}` keeps Carbon's lenient date parsing (`2027-02-30` rolls over,
  `today` works) until API v3; it is the only route that takes a date address. The ASCII
  transliteration (voku's map) stays for slugs and for the Nostr `t` tags, whose payload hash decides
  a republish (`docs/bridges.toml`, `deferred`).

## API authentication

- **`GET api/user` without `Accept` and with an invalid bearer token** (owner and console, 2026-12-02).
  The PHP portal (`auth:sanctum`, the request does not expect JSON) redirected 302 to `/login` with an
  HTML redirect page; this app answers 401 `application/json` `{"message":"Unauthenticated."}`. With
  `Accept: application/json` both answered the same 401.
- **`GET api/meetup` anonymously** (owner, P8 repair phase, 2026-12-01). The route takes the API token
  its PHP route group lacked (`Route::resource('meetup', ...)->only(['index'])` outside `auth:sanctum`,
  so `abort_unless($user, 401)` refused every caller). An anonymous caller gets the token guard's
  `"Unauthenticated."` instead of the PHP portal's empty abort message.

## API pickers and lookups

- **`GET api/countries?selected=...`** (owner, P8 repair phase, 2026-12-01). A single or blank
  `selected` selects like a list of one or none, as the sibling pickers (cities, courses, lecturers) read
  it. The PHP portal answered 500 (a TypeError in `array_filter($selected, 'is_numeric')`,
  `app/Http/Controllers/Api/CountryController.php`).
- **`GET api/courses/{course}` and `GET api/lecturers/{lecturer}` with a key that is not a number**
  (owner, P8 repair phase, 2026-12-01). Route model binding fails with 404 `No query results for model
  [...]` instead of the PHP portal's 500 from Postgres rejecting the key.

## Course dates: authorization

- **`POST api/course-events` for a course the user does not own** (owner and console, 2026-12-02). The
  PHP portal's `StoreCourseEventRequest` authorized only `create` (always true), so it answered 201 and
  inserted the date, its `api_changes` row and the broadcast. This app asks the course policy
  (`createForCourse`, as the date form does) and answers 403 `This action is unauthorized.` without
  writing.
- **MCP tool `create-course-event` with a foreign `course_id`** (console, 2026-12-04, after the p6-mcp
  review). The same gap in the PHP portal's `CreateCourseEventTool`; this app answers an MCP error
  (`"Nur der Ersteller des Kurses oder ein Super-Admin darf Kurs-Events für diesen Kurs anlegen."`)
  without writing.

## Services

- **Service form without any address** (owner, P8 repair phase, 2026-12-01). The form reports
  `url_clearnet` "Mindestens eine URL oder IP muss angegeben werden." (the PHP portal's own key and text,
  `app/Livewire/Forms/ServiceForm.php`) with 422, where the PHP portal threw an empty
  ValidationException that saved nothing and said nothing.

## Login and accounts

- **Encrypted user fields on logout** (console, 2026-12-04). The PHP portal re-encrypted
  `users.email` and `users.public_key` with a fresh nonce on every user save (CipherSweet observer),
  and its logout saved the user (cycling the remember token). This app re-encrypts in its user updating
  hook, which runs for model saves only; its logout (also the mobile account switch) cycles the token
  with a query and runs no hook. Same plaintext; the blind indexes stayed strictly compared.
- **Remember token on logout** (console, 2026-12-04). This app's logout always cycles the remember
  token, also for a user whose token was NULL; the PHP portal cycled only an existing one. No functional
  effect.
- **Mobile LNURL completion consumes the login key** (console, 2026-12-04). `GET auth/mobile/complete/{k1}`
  deletes the `login_keys` row (`src/http/handlers/auth/mobile.rs`); in the PHP portal the key stayed and
  a replayed completion URL minted a second token.
- **A k1 buys one mobile token** (owner decision A1, 2026-12-06). The PHP portal's `POST api/mobile/token`
  traded the same k1 and event for a fresh token as often as it was posted within five minutes; this
  app spends the k1 atomically on the first token (`src/login/mod.rs` `spend_k1`) and answers a second
  exchange 400 `{"status": "ERROR", "reason": "Signature was NOT VERIFIED"}`. The device keeps its first
  token row and id.
- **LNURL callback throttle** (owner decision A1, 2026-12-06). `GET api/lnurl-auth-callback` is
  throttled per client address at 10 a minute under its own bucket (`src/routes/api.rs`), because every
  new key creates an account; responses carry `X-RateLimit-Limit: 10`. The PHP portal had no throttle.
- **Account merge audit** (console, 2026-12-04). Merging two accounts also repoints the foreign keys the
  PHP portal missed (`src/login/merge.rs`: `ADDED_CREATED_BY_TABLES`, `ADDED_USER_ID_TABLES`,
  `ADDED_PIVOT`), so the `merge_audits.moved_counts` row also counts `created_by:tags`,
  `user_id:api_changes`, `user_id:meetup_event_nostr_rsvps`, `user_id:webhook_subscriptions` and
  `meetup_event_rsvp_times`.
- **Nostr profile job after account deletion** (console, 2026-12-04). The profile fetch job queued by a
  Nostr login finds no user after the account is deleted and does nothing; the PHP portal's job failed
  with ModelNotFoundException into `failed_jobs`.

## Normalizations dropped with the PHP side

These rules in `tools/parity/lib/diff.py` existed only because the two sides were different stacks:

- `old-host-echo`: the PHP built-in server echoed the request `Host` as a response header.
- `new-cors-vary`: this app's CORS layer adds `Vary: access-control-request-method,
  access-control-request-headers`, which the PHP portal never sent. Both sides now send it.
- `new-request-id`: `X-Request-Id` was present only on this app. It is now compared as `<request-id>`
  when both sides send one generated ID (`request-id`).
- `html-redesign-body`: HTML pages were a redesign, so their bodies were not compared. Reference and
  candidate render the same pages, so HTML bodies are compared strictly.
- The Livewire-era semantic comparison of the write scenarios (`lib/semantic.py`, `lib/session.py`):
  the PHP side spoke Livewire, this app Inertia, and the harness translated both into one comparable
  outcome. Both sides now speak Inertia; the translation table (`write-new-mapping.json`) stays, its
  Livewire half is gone.

## Exclusions dropped with the PHP side (decision 4)

Routes that only the PHP portal had, removed from `tools/parity/exclusions.json` and
`tools/parity/write-inventory.json` because the gates now read this app's route list:

- Laravel Horizon dashboard and its JSON API (`horizon/*`, 18 read and 4 write routes).
- Livewire and Flux runtime assets and transports (`flux/*`, `livewire-7e6ffd6c/*`, `livewire/update`,
  `livewire-{hash}/update`, `livewire-{hash}/upload-file`).
- E-mail verification (`verify-email`, `verify-email/{id}/{hash}`).
- `sanctum/csrf-cookie`, `storage/{path}` (GET and the temporary upload `PUT`), the any-method
  redirects of `/`, `{country}/settings` and `{country}/venues` (this app has GET routes there), and the
  PHP spelling `GET|POST|HEAD broadcasting/auth` (this app has `POST broadcasting/auth`).
- `schema-exclusions.json` `migrations`: each framework kept its own migration bookkeeping under the same
  table name. Reference and candidate share one layout, so `--schema` compares it.

Two exclusions fell because their reason was the PHP side, and their routes joined the read corpus:
`GET docs/api` and `GET docs/api.json` waited for an accepted.json header extension against the PHP
portal's web stack. `ANY api/{fallback}` (new in this app) joined as well.

## Expectations changed to this app's values (decision 3)

Calibration cases whose expected value had been the PHP portal's answer now expect this app's answer.
Each change is the value the reference (c7d48cc) returned in the B1 calibration run:

| Case | Was (PHP portal) | Now (reference) | Deviation above |
|---|---|---|---|
| `compat-sanctum` `wrong-secret#no-accept` | 302 to `/login` | 401 | API authentication |
| `course-events:store-foreign-course` | 201, 1 `course_events` row, at least 1 broadcast | 403, no row, no broadcast | Course dates: authorization |
| `services:livewire-create` step `no-url` | 200, no error | 422 | Services |
| `auth:mobile-lightning` | 1 `login_keys` row left | 0 rows | Mobile LNURL completion consumes the login key |
| `auth:mobile-token` step `token-again` | 200, a new token | 400 | A k1 buys one mobile token |
| `settings:livewire-delete-user` | failed job `FetchNostrProfileJob` (`ModelNotFoundException`) | no failed job | Nostr profile job after account deletion |

These are the eight calibration failures (in six cases: one from `--compat-sanctum`, seven from
`--write-selftest`) the first B1 calibration runs reported on 2026-12-06; every other expectation
already matched.

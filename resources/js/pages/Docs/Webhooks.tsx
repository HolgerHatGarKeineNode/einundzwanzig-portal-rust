import { Button, Heading } from '@fluxui-dev/react';
import {
    ArrowPathIcon,
    ArrowUpRightIcon,
    ArrowUturnRightIcon,
    BoltIcon,
    ChatBubbleLeftRightIcon,
    CheckBadgeIcon,
    ClockIcon,
    DocumentTextIcon,
    EyeSlashIcon,
    KeyIcon,
    LockClosedIcon,
    MinusCircleIcon,
    PauseCircleIcon,
    PowerIcon,
    ShieldCheckIcon,
    ShieldExclamationIcon,
    Square2StackIcon,
    UserMinusIcon,
    WrenchScrewdriverIcon,
    XCircleIcon,
} from '@fluxui-dev/react/icons';

import { A, Box, C, Code, DocSection, DocsLayout, DocTable, Fmt, Mono, P } from '@/components/docs/docs-kit';
import type { DocsWebhooksProps } from '@/types/pages/docs';

import { webhookReceiver, webhookRegistration, webhookRegistrationResponse } from './samples';

/** `/docs/webhooks`, the old `livewire/docs/webhooks.blade.php`; the text is the old one, word for word. */
export default function DocsWebhooks({
    seo,
    subscriptionsUrl,
    changesUrl,
    resources,
    timeoutSeconds,
    autoDisableAfter,
    requiresApproval,
    pruneDays,
    backoffSeconds,
    contactNpub,
    apiReferenceUrl,
    websocketsUrl,
}: DocsWebhooksProps) {
    const schedule = retrySchedule(backoffSeconds);
    const retryWindow = duration(backoffSeconds.reduce((sum, seconds) => sum + seconds, 0));
    const dm = contactNpub ? (
        <A href={`https://njump.me/${contactNpub}`} external>
            Nostr DM
        </A>
    ) : null;

    return (
        <DocsLayout
            seo={seo}
            eyebrow="Webhooks"
            title="Outbound webhooks"
            apiReferenceUrl={apiReferenceUrl}
            nav={
                <Button href={websocketsUrl} variant="ghost" size="sm" icon={BoltIcon}>
                    WebSockets
                </Button>
            }
            lead="Register a URL and get a signed HTTP POST for every create, update and delete of a meetup or a meetup date — no poller, no resident socket process, no cursor state to keep on your side."
        >
            <section className="flex flex-col gap-4">
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    <Box level={2} tone="accent" icon={ArrowUpRightIcon} title="The webhook — we call you">
                        <P muted>
                            One POST per changed record, with the full object in the body and an HMAC signature in the
                            header. Retried on a backoff schedule, at-least-once. All you run is an HTTP endpoint.
                        </P>
                    </Box>
                    <Box
                        level={2}
                        tone="success"
                        icon={ShieldCheckIcon}
                        title={
                            <>
                                <A href={changesUrl}>GET /api/changes</A> — the safety net
                            </>
                        }
                    >
                        <P muted>
                            The same envelopes, cursor-paginated and replayable for {pruneDays} days. Public, no token.
                            It is how you close a gap after an outage on either side, and how you find out what happened
                            while your subscription was pending or paused.
                        </P>
                    </Box>
                </div>
                <Box level={2} tone="accent" icon={ArrowPathIcon}>
                    <P>
                        <strong>Do not build only the first half.</strong> Deliveries are attempted only while your
                        subscription is approved, active and not auto-disabled — nothing is stored up for the time it
                        was not. A receiver that cannot answer "what did I miss?" with a single <C>since=</C> call has
                        an unbounded hole in it. The webhook says <em>now</em>, the endpoint says <em>completely</em>.
                    </P>
                </Box>
            </section>

            <DocSection
                title="Registering a subscription"
                lead={
                    <>
                        Four authenticated endpoints under <C>{subscriptionsUrl}</C>, or the same thing with buttons
                        under <C>/&lt;country&gt;/settings/webhooks</C> in the portal. Only your own subscriptions are
                        ever visible to you.
                    </>
                }
            >
                <Code label="Registering with curl">{webhookRegistration(subscriptionsUrl, resources)}</Code>
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
                    <Box tone="warn" icon={KeyIcon} title="The secret, once">
                        <P className="text-sm">
                            Generated server-side, returned in the <C>201</C> below, and never again afterwards — unless
                            you register with <C>reveal_secret: true</C>, which lets you read it back later. Store it
                            before you close the terminal.
                        </P>
                    </Box>
                    <Box icon={CheckBadgeIcon} title={requiresApproval ? 'Then it waits' : 'Live immediately'}>
                        <P className="text-sm">
                            {requiresApproval ? (
                                <>
                                    A new subscription is <C>pending</C> and receives nothing until an operator approves
                                    it.{' '}
                                    {dm ? (
                                        <>
                                            We do not promise a turnaround — we could not keep one; if nothing happens,
                                            ask by {dm}.{' '}
                                        </>
                                    ) : null}
                                    Run a catch-up over <C>/api/changes</C> as your first act once it is live.
                                </>
                            ) : (
                                <>
                                    Approval is switched off on this installation: the subscription is <C>active</C> the
                                    moment you create it. Run a catch-up over <C>/api/changes</C> anyway, or your cache
                                    starts out incomplete.
                                </>
                            )}
                        </P>
                    </Box>
                    <Box icon={LockClosedIcon} title="What we refuse">
                        <P className="text-sm">
                            <C>https</C> only, and the hostname has to resolve to a public, routable address — loopback,
                            RFC1918, link-local and the cloud metadata address are rejected with a <C>422</C>. Checked
                            again at delivery time, so a hostname repointed inwards later stops being delivered to.
                        </P>
                    </Box>
                </div>
                <div className="flex flex-col gap-2">
                    <Code label="Answer to the registration">
                        {webhookRegistrationResponse(resources, requiresApproval)}
                    </Code>
                    <P muted className="text-sm">
                        <C>resources</C> accepts {resources.join(' and ')} today. Anything else is a <C>422</C> rather
                        than a subscription that silently never fires.
                    </P>
                </div>
            </DocSection>

            <DocSection
                title="The headers on every delivery"
                lead={
                    <>
                        Four of them, and the body is <C>application/json</C>. This is the whole contract; nothing else
                        about the request is promised.
                    </>
                }
            >
                <DocTable
                    rowHeader
                    columns={['Header', 'Value', 'What it is for']}
                    rows={headers.map((header) => [
                        <Mono key="n" strong>
                            {header.name}
                        </Mono>,
                        <span key="v" className="font-mono text-sm wrap-anywhere">
                            {header.value}
                        </span>,
                        <span key="w" className="text-ink-muted">
                            <Fmt>{header.note}</Fmt>
                        </span>,
                    ])}
                />
            </DocSection>

            <DocSection
                title="Verifying the signature in TypeScript"
                lead={
                    <>
                        Copy-paste, no dependencies. The signature is{' '}
                        <C>hash_hmac('sha256', timestamp + '.' + rawBody, secret)</C> in lowercase hex — GitHub's{' '}
                        <C>X-Hub-Signature-256</C> idea with the timestamp mixed in against replay, but{' '}
                        <strong>without</strong> the <C>sha256=</C> prefix. Or ignore the signature entirely: it is a
                        proof offered, not a hurdle imposed.
                    </>
                }
            >
                <Code label="TypeScript receiver">
                    {webhookReceiver(resources, changesUrl, timeoutSeconds, autoDisableAfter)}
                </Code>
                <Box tone="accent" icon={ShieldExclamationIcon} title="Five rules for the secret">
                    <ol className="flex max-w-[72ch] list-decimal flex-col gap-2 ps-5 leading-relaxed text-pretty text-ink-muted">
                        <li>
                            Keep it in your own secret manager or an environment variable — never in the repository,
                            never in a log line.
                        </li>
                        <li>
                            Verify against the <strong className="text-ink">raw request body</strong>, before any JSON
                            parsing. Re-serialising and re-signing will not match.
                        </li>
                        <li>
                            Use a constant-time comparison: <C>crypto.timingSafeEqual()</C> in Node,{' '}
                            <C>hash_equals()</C> in PHP, <C>hmac.compare_digest()</C> in Python. Never <C>==</C> on the
                            two hex strings.
                        </li>
                        <li>
                            Check <C>X-Portal-Timestamp</C> is recent before accepting, so a captured request cannot be
                            replayed later even with a valid signature.
                        </li>
                        <li>
                            Treat a compromise like a password leak: ask for the subscription to be deleted and
                            recreated rather than trying to rotate in place.
                        </li>
                    </ol>
                </Box>
            </DocSection>

            <DocSection
                title="Success, retries and auto-disable"
                lead={
                    <>
                        <strong className="text-ink">
                            Success is any <C>2xx</C> within {timeoutSeconds} seconds.
                        </strong>{' '}
                        Everything else — a non-2xx, a redirect, a timeout, a refused connection — is a failed attempt.
                        Answer first and do your work afterwards; a receiver that finishes its own processing before
                        replying is the usual cause of a timeout.
                    </>
                }
            >
                <DocTable
                    rowHeader
                    columns={['Attempt', 'Waits', 'After the change']}
                    rows={schedule.map((step) => [
                        <Mono key="a" strong>
                            {step.attempt}
                        </Mono>,
                        <Mono key="d">{step.delay}</Mono>,
                        <Mono key="c">{step.cumulative}</Mono>,
                    ])}
                />
                <div className="flex flex-col gap-4">
                    <Box
                        tone="accent"
                        icon={XCircleIcon}
                        title={`${schedule.length} attempts over ${retryWindow}, then the delivery is failed`}
                    >
                        <P muted>
                            After the last attempt the delivery is marked failed and the subscription's{' '}
                            <C>consecutive_failures</C> goes up by one — one failed <em>delivery</em>, not one failed
                            attempt. A single successful delivery resets that counter to zero.
                        </P>
                    </Box>
                    <Box
                        tone="warn"
                        icon={PowerIcon}
                        title={`${autoDisableAfter} failed deliveries in a row disable the subscription`}
                    >
                        <P muted>
                            Counted across events, not within one event's retries. From then on{' '}
                            <strong className="text-ink">no further deliveries are even queued</strong>, and the gap is
                            yours to close over <C>/api/changes</C> once you are back. Re-enable it yourself with{' '}
                            <C>{'PATCH {"active": true}'}</C> — which also clears the failure count — or through the
                            settings page. We do not resume on our own: an endpoint that has been dead for{' '}
                            {autoDisableAfter} deliveries has earned a human's attention.
                        </P>
                    </Box>
                    <Box
                        tone="accent"
                        icon={WrenchScrewdriverIcon}
                        title={
                            <>
                                Recovery: <C>webhook:retry</C>
                            </>
                        }
                    >
                        <P muted>
                            An operator command, not an API: <C>php artisan webhook:retry &lt;id&gt;</C> re-queues every
                            delivery of one subscription that we gave up on. It deliberately refuses while the
                            subscription is pending, paused or disabled — re-enabling is the owner's decision, and
                            requeueing behind their back would defeat the auto-disable.{' '}
                            {dm ? <>Ask for it by {dm} if you need it;</> : 'Ask an operator for it if you need it;'}{' '}
                            for a gap you can close yourself, <C>/api/changes</C> is faster.
                        </P>
                    </Box>
                </div>
            </DocSection>

            <DocSection
                title="Delivery semantics"
                lead={
                    <>
                        <strong className="text-ink">At-least-once.</strong> Build the receiver so a repeat costs
                        nothing, because a repeat will happen — a timeout on our side after your side already committed
                        looks exactly like a failure to us.
                    </>
                }
            >
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    <Box title="Deduplicate on two keys">
                        <P muted>
                            <C>X-Portal-Delivery</C> is stable across every retry of the same delivery — the natural
                            idempotency key for the webhook path. <C>sequence</C> in the body identifies the CHANGE and
                            is the same number <C>/api/changes</C> hands out, so it is the key that deduplicates across
                            both paths. If you consume both, key on <C>sequence</C>.
                        </P>
                    </Box>
                    <Box title="Gap recovery">
                        <P muted>
                            Keep the highest <C>sequence</C> you have applied, persisted. A gap, a restart, an
                            auto-disable, an outage on either side — all of them are the same single call:{' '}
                            <C>{`GET ${changesUrl}?since=<sequence>`}</C>. Beyond {pruneDays} days the log is pruned and
                            the answer carries <C>cursor_expired: true</C>: re-read the regular endpoints in full and
                            continue from the <C>next_since</C> of that same answer.
                        </P>
                    </Box>
                    <Box
                        title={
                            <>
                                Deletions: <C>data: null</C>, plus <C>previous</C>
                            </>
                        }
                    >
                        <P muted>
                            Nothing here is soft-deleted, so a <C>deleted</C> envelope is the only place the identifiers
                            of a gone record still exist. <C>data</C> is <C>null</C> and <C>previous</C> carries what
                            you need to invalidate the right cache entry:
                        </P>
                        <dl className="divide-y divide-line text-sm">
                            {previousFields.map((row) => (
                                <div key={row.resource} className="flex flex-wrap gap-x-4 py-2">
                                    <dt className="font-mono font-semibold">{row.resource}</dt>
                                    <dd className="font-mono text-ink-muted">{row.fields}</dd>
                                </div>
                            ))}
                        </dl>
                    </Box>
                    <Box title="Which language a tag name is in">
                        <P muted>
                            Tags are multilingual and the envelope is written once, at the moment of the change — so{' '}
                            <C>name</C> is in the language of the request that CAUSED the change, not in one you can ask
                            for. You never have to guess which: <C>locale</C> names it, and <C>translations</C> carries
                            every other language of the same tag. Pick from there instead of trusting <C>name</C>.
                        </P>
                        <P muted>
                            Every tag also carries <C>name_locale</C> with exactly the same value. It is the older name
                            of the same field and stays for parsers that already read it; new receivers should read{' '}
                            <C>locale</C>.
                        </P>
                    </Box>
                </div>
            </DocSection>

            <DocSection
                title="The payload"
                lead={
                    <>
                        The body is the envelope from the change log, unchanged — the same bytes <C>GET /api/changes</C>{' '}
                        returns, because it is built once and stored, not rebuilt per transport. One parser covers both.{' '}
                        <C>data</C> follows the shape of the matching REST resource, so you do not need a second set of
                        types either.
                    </>
                }
            >
                {payloadExamples.map((example) => (
                    <div key={example.title} className="flex flex-col gap-3">
                        <Heading level={3} size="lg" className="font-mono text-lg font-semibold">
                            {example.title}
                        </Heading>
                        <P muted className="text-sm">
                            <Fmt>{example.note}</Fmt>
                        </P>
                        <Code label={`Example ${example.title}`}>{example.json}</Code>
                    </div>
                ))}
                <Box tone="accent" icon={UserMinusIcon}>
                    <P>
                        <strong>There is no author in the envelope.</strong> Who made a change is kept in our own column
                        and never posted out: an outbound payload that named the acting user would be a public author
                        index. If you need attribution for a record, it is the record's own <C>created_by</C>, nothing
                        more.
                    </P>
                </Box>
            </DocSection>

            <DocSection
                title="Six things that go wrong"
                lead="None of these produce a useful error message on your side. That is what they have in common, and why they are listed here rather than left to be discovered."
            >
                <div className="flex flex-col gap-4">
                    {pitfalls.map((pitfall) => (
                        <Box key={pitfall.title} tone="accent" icon={pitfall.icon} title={<Fmt>{pitfall.title}</Fmt>}>
                            <P muted>
                                <Fmt>{pitfall.body}</Fmt>
                            </P>
                        </Box>
                    ))}
                </div>
            </DocSection>

            <DocSection
                title="Gaps, accepted on purpose"
                lead={
                    <>
                        None of these are oversights. They are listed so you can decide whether they are a price you can
                        pay — and every one of them is survivable in the same way: <C>/api/changes</C>.
                    </>
                }
            >
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    {gaps(resources, requiresApproval).map((gap) => (
                        <Box key={gap.title} icon={MinusCircleIcon} title={<Fmt>{gap.title}</Fmt>}>
                            <P muted>
                                <Fmt>{gap.body}</Fmt>
                            </P>
                        </Box>
                    ))}
                </div>
            </DocSection>

            <DocSection title="Operations">
                <div className="flex flex-col gap-4">
                    <Box tone="accent" icon={BoltIcon} title="Need it faster than a queued POST?">
                        <P muted>
                            The same envelopes go out over two public WebSocket channels within milliseconds, without
                            authentication — and without any of the guarantees on this page. That transport, its channel
                            names and its own accepted gaps are documented at{' '}
                            <A href={websocketsUrl}>/docs/websockets</A>. Both transports read the same change log, so{' '}
                            <C>sequence</C> deduplicates across all three paths.
                        </P>
                    </Box>
                    <Box tone="accent" icon={ChatBubbleLeftRightIcon} title="Missing a resource?">
                        <P muted>
                            Cities, courses, course events and lecturers are in the change log but not on the webhook
                            offer; widening it is a config change, not a feature. Say so — with the resource you need by
                            name — on{' '}
                            <A href="https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal/issues" external>
                                the issue tracker
                            </A>
                            .
                        </P>
                    </Box>
                </div>
            </DocSection>
        </DocsLayout>
    );
}

/** The old `duration()`: `immediately`, `X h Y min`, either part dropped when zero. */
function duration(seconds: number): string {
    if (seconds === 0) return 'immediately';
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    return [hours > 0 ? `${hours} h` : null, minutes > 0 ? `${minutes} min` : null].filter(Boolean).join(' ');
}

function retrySchedule(backoff: number[]) {
    const schedule = [{ attempt: 1, delay: 'immediately', cumulative: 'immediately' }];
    let elapsed = 0;
    backoff.forEach((seconds, index) => {
        elapsed += seconds;
        schedule.push({ attempt: index + 2, delay: `+${duration(seconds)}`, cumulative: `+${duration(elapsed)}` });
    });
    return schedule;
}

const headers = [
    {
        name: 'X-Portal-Event',
        value: '<resource>.<action>',
        note: 'Which change this is, without parsing the body: `meetup-event.updated`, `meetup.deleted`, and so on. Same names the WebSocket channel uses.',
    },
    {
        name: 'X-Portal-Delivery',
        value: '<delivery id>',
        note: 'The idempotency key. It stays the SAME across every retry of this delivery, which is what makes it usable as one — a retry is not a new event.',
    },
    {
        name: 'X-Portal-Timestamp',
        value: '<unix seconds>',
        note: 'The moment of THIS attempt, not of the change. It is part of the signed string, so a retry six hours later carries a fresh timestamp and a different signature over an identical body. The moment of the change is `occurred_at` inside the body.',
    },
    {
        name: 'X-Portal-Signature',
        value: "hash_hmac('sha256', timestamp + '.' + rawBody, secret)",
        note: 'Lowercase hex, **without** a `sha256=` prefix — that is where this differs from GitHub, whose idea it otherwise is. Verify against the raw body before parsing.',
    },
];

const previousFields = [
    { resource: 'meetup', fields: 'slug, city_id' },
    { resource: 'meetup-event', fields: 'meetup_id' },
];

const payloadExamples = [
    {
        title: 'meetup-event.updated',
        note: 'The envelope, byte for byte as `GET /api/changes` returns it — it is stored once and shipped, not rebuilt per transport. `data` is the object in the shape of the REST resource, with no `data` wrapper inside, because the REST API does not use one either.',
        json: `{
  "action": "updated",
  "resource": "meetup-event",
  "id": 1234,
  "sequence": 90412,
  "occurred_at": "2026-09-03T16:23:11+00:00",
  "api_version": "2.0.0",
  "data": {
    "id": 1234,
    "meetup_id": 77,
    "title": "Bitcoin-Stammtisch #42",
    "start": "2026-09-18T18:00:00.000000Z",
    "end": null,
    "start_iso": "2026-09-18T18:00:00+00:00",
    "end_iso": null,
    "location": "Bürgerhaus, Seiteneingang",
    "osm_type": "way",
    "osm_id": 123456789,
    "osm_name": "Bürgerhaus",
    "osm_address": "Hauptstraße 1, 90402 Nürnberg",
    "osm_lat": "49.4521000",
    "osm_lon": "11.0767000",
    "description": "Offener Abend, jeder ist willkommen.",
    "link": "https://example.org/stammtisch",
    "links": [
      {"url": "https://example.org/stammtisch", "label": null},
      {"url": "https://t.me/stammtisch", "label": "Telegram"}
    ],
    "tags": [
      {
        "id": 5,
        "type": "meetup_event",
        "name": "Vortrag",
        "locale": "de",
        "name_locale": "de",
        "slug": "vortrag",
        "featured": true,
        "approved": true,
        "translations": {"de": "Vortrag", "en": "Talk", "cs": "Přednáška"}
      }
    ],
    "recurrence_type": null,
    "recurrence_day_of_week": null,
    "recurrence_day_position": null,
    "recurrence_interval": 1,
    "recurrence_end_date": null,
    "recurrence_end_date_iso": null,
    "created_by": 3,
    "created_at": "2025-12-30T20:20:10.000000Z",
    "created_at_iso": "2025-12-30T20:20:10+00:00",
    "updated_at": "2026-09-03T16:23:11.000000Z",
    "updated_at_iso": "2026-09-03T16:23:11+00:00"
  },
  "links": {
    "self": null
  }
}`,
    },
    {
        title: 'meetup.updated — the second delivery of the same write',
        note: 'Immediately after the date above, sequence 90413 carries the meetup itself: saving a date recalculates the activity state of the meetup that owns it. Two records changed, so two deliveries. Look at `sequence` — it is one higher, not a repeat. Only a subscription that includes `meetup` in its `resources` sees this one.',
        json: `{
  "action": "updated",
  "resource": "meetup",
  "id": 77,
  "sequence": 90413,
  "occurred_at": "2026-09-03T16:23:11+00:00",
  "api_version": "2.0.0",
  "data": {
    "id": 77,
    "name": "Bitcoin Meetup Dortmund",
    "slug": "bitcoin-meetup-dortmund",
    "city_id": 12,
    "is_active": true,
    "last_event_at": "2026-09-18T18:00:00.000000Z",
    "…": "the full MeetupResource shape"
  },
  "links": {
    "self": null
  }
}`,
    },
    {
        title: 'meetup-event.deleted',
        note: '`data` is null — the record is gone, and no model in this application uses soft deletes. What you get instead is `previous`: the last known identifiers, enough to invalidate a cache entry by hand. This is the one event you cannot reconstruct from any read endpoint afterwards.',
        json: `{
  "action": "deleted",
  "resource": "meetup-event",
  "id": 1234,
  "sequence": 90598,
  "occurred_at": "2026-09-04T08:02:44+00:00",
  "api_version": "2.0.0",
  "data": null,
  "links": {
    "self": null
  },
  "previous": {
    "meetup_id": 77
  }
}`,
    },
];

const pitfalls = [
    {
        icon: DocumentTextIcon,
        title: 'Signing a re-serialised body never matches.',
        body: 'The signature is computed over the bytes we sent. Parse the JSON, serialise it again and you have a different byte string — different key order, different spacing, `\\/` instead of `/`, escaped unicode. The HMAC is then correct for a body nobody sent. In Express that means `express.raw()` instead of `express.json()`; in a Next.js route handler `await request.text()` before anything else.',
    },
    {
        icon: Square2StackIcon,
        title: 'One write can produce two deliveries. That is not a double send.',
        body: 'Saving a meetup date recalculates the activity state of the meetup that owns it. If `is_active` or `last_event_at` change with it, a second envelope goes out for the `meetup` resource — right after the `meetup-event` one, with the next `sequence`. Both are real changes to two different records. The rule is "one delivery per changed record", never "one per request". A subscription that lists only one of the two resources sees only its half.',
    },
    {
        icon: ClockIcon,
        title: 'A retry carries a new timestamp and a new signature over the same body.',
        body: '`X-Portal-Timestamp` is the moment of the attempt, so the signed string changes on every retry while the body stays identical. Cache nothing on the signature, and do not treat a new signature as a new event — `X-Portal-Delivery` is what stays the same. The moment of the CHANGE is `occurred_at`, inside the body.',
    },
    {
        icon: ArrowUturnRightIcon,
        title: 'A redirect is a failure, not a hop.',
        body: 'We never follow one, cross-host or not, and a 3xx is scored exactly like any other non-2xx: the attempt failed. If your endpoint moved, PATCH the subscription — a redirect at the old address will burn through the retry schedule and count towards the auto-disable instead.',
    },
    {
        icon: EyeSlashIcon,
        title: 'The secret is shown once, and the list endpoint will not show it again.',
        body: 'It is generated server-side (32 random bytes) and returned in the `201` of the creation call. After that `GET`/`PATCH` omit it, because it is stored encrypted and the plaintext is gone from our side of the conversation too. The one exception is a subscription created with `reveal_secret: true`, which lets its owner read it back later. Lost it without that flag? Delete and recreate — there is no in-place rotation.',
    },
    {
        icon: PauseCircleIcon,
        title: 'Nothing is queued while a subscription is pending, paused or disabled.',
        body: 'A delivery row is created only for a subscription that is approved, active and not auto-disabled. Everything that changes while yours is none of those never becomes a delivery at all — there is no backlog waiting for you. That window is exactly what `GET /api/changes?since=` is for, and it is the reason the very first thing a receiver should do after being approved is a catch-up.',
    },
];

function gaps(resources: string[], requiresApproval: boolean) {
    return [
        {
            title: 'No in-place secret rotation',
            body: 'Rotating means delete and recreate, which means a new subscription id and a gap between the two. Plan the gap with a catch-up over `/api/changes`; the new subscription does not receive what happened before it existed.',
        },
        {
            title: `Only ${resources.join(' and ')} can be subscribed`,
            body: 'The change log carries six resources; the webhook offer is deliberately narrower, because a URL we POST to is a liability we take on per subscription. The other four are a config-level addition (`einundzwanzig.webhooks.allowed_resources`) whenever a consumer asks for one by name.',
        },
        {
            title: 'No ordering guarantee',
            body: 'One queued job per delivery, several workers, and a retry schedule that spans hours: a delivery that failed twice can arrive after a newer one. `sequence` is strictly increasing and gap-free at the source, so a gap you can see is a gap you can fix — sort by it, deduplicate by it, use it as the cursor.',
        },
        {
            title: 'No delivery log you can read',
            body: 'Every attempt is recorded on our side (response code, attempt count, the payload as sent), but there is no endpoint that hands it to you. If a delivery is missing, `/api/changes` answers the question "what did I not get" without asking us. `webhook:retry` is an operator command, not an API.',
        },
        {
            title: 'The approval gate is manual, and so is re-enabling',
            body: requiresApproval
                ? 'A new subscription starts `pending` and receives nothing until an operator approves it — portal accounts are cheap (Nostr/LNURL login) and a webhook makes this server POST to an arbitrary URL, so one manual flip per known consumer is the abuse brake. The approval belongs to the URL: changing it sends the subscription back to `pending`. The same holds after an auto-disable: we do not resume by ourselves, the owner does (`PATCH {"active": true}`).'
                : 'Approval is switched off on this installation, so a new subscription is live immediately. After an auto-disable we still do not resume by ourselves — the owner does (`PATCH {"active": true}`).',
        },
        {
            title: 'No `truncated` flag, unlike the WebSocket',
            body: "The socket drops `data` for an envelope above Reverb's size limit and marks it `truncated: true`. A webhook has no such limit and therefore no such flag: you always get the complete object. If you also consume the socket, keep handling `truncated` there — the two transports differ on exactly this one field.",
        },
    ];
}

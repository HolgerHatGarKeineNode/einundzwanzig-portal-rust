import {
    ArrowPathIcon,
    ArrowPathRoundedSquareIcon,
    BoltIcon,
    ChatBubbleLeftRightIcon,
    ClockIcon,
    EllipsisHorizontalCircleIcon,
    ExclamationTriangleIcon,
    LinkSlashIcon,
    MinusCircleIcon,
    ScissorsIcon,
    ShieldCheckIcon,
    Square2StackIcon,
    WrenchScrewdriverIcon,
} from '@fluxui-dev/react/icons';
import { Heading } from '@fluxui-dev/react';
import { Fragment } from 'react';

import { A, Box, C, Code, DocSection, DocsLayout, DocTable, Fmt, Mono, Note, P } from '@/components/docs/docs-kit';
import type { DocsWebsocketsProps } from '@/types/pages/docs';

import { websocketClient } from './samples';

/** `/docs/websockets`, the old `livewire/docs/websockets.blade.php`; the text is the old one, word for word. */
export default function DocsWebsockets({
    seo,
    connection,
    changesUrl,
    maxBroadcastBytes,
    pruneDays,
    resourceNames,
    apiReferenceUrl,
    webhooksUrl,
}: DocsWebsocketsProps) {
    const bytes = maxBroadcastBytes.toLocaleString('en-US').replaceAll(',', ' ');

    return (
        <DocsLayout
            seo={seo}
            eyebrow="Realtime"
            title="Realtime change feed"
            apiReferenceUrl={apiReferenceUrl}
            lead="Learn that a meetup, a date, a city, a course, a course event or a lecturer was created, changed or deleted — instead of diffing a fresh export against an old cache."
        >
            <section className="flex flex-col gap-4">
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    <Box
                        level={2}
                        tone="success"
                        icon={ShieldCheckIcon}
                        title={
                            <>
                                <A href={changesUrl}>GET /api/changes</A> — the reliable way
                            </>
                        }
                    >
                        <P muted>
                            A cursor-paginated change log. It replays, it survives your downtime, and it is the only
                            place a deletion can ever be learned about after the fact. Public, no token, same 60
                            requests/minute as the rest of the read API. If you build only one half, build this one.
                        </P>
                    </Box>
                    <Box level={2} tone="accent" icon={BoltIcon} title="The WebSocket — the fast way">
                        <P muted>
                            Two public channels on a Laravel Reverb server (Pusher protocol), no authentication. You
                            hear about a change within milliseconds instead of within a poll interval. It carries no
                            guarantee of any kind: not delivery, not retry, not replay, not ordering across a reconnect.
                        </P>
                    </Box>
                </div>
                <Box level={2} tone="accent" icon={ArrowPathIcon}>
                    <P>
                        <strong>
                            After every reconnect, catch up over <C>/api/changes</C>.
                        </strong>{' '}
                        Not only after the first connect — after every single one. Nothing that happened while your
                        socket was down was queued for you, and no error will tell you that you missed it. The two
                        halves are one design: the socket says <em>now</em>, the endpoint says <em>completely</em>.
                    </P>
                </Box>
            </section>

            <DocSection title="Connecting">
                {connection.published ? null : (
                    <Box tone="warn" icon={WrenchScrewdriverIcon}>
                        <P>
                            <strong>The socket is not published in this environment yet.</strong> The app key in curly
                            braces below is a placeholder named after the environment variable it will come from. Every
                            value on this page is read from the running configuration, so the moment the server is
                            deployed they appear here by themselves — there is nothing on this page to keep up to date
                            by hand.
                        </P>
                    </Box>
                )}
                <DocTable
                    rowHeader
                    columns={['Setting', 'Value']}
                    rows={[
                        ['WebSocket URL', <Mono key="url">{connection.url}</Mono>],
                        [
                            'Host',
                            <>
                                <Mono>{connection.host}</Mono>
                                <Note>
                                    The socket has its own hostname with its own certificate — it is not the portal
                                    domain. The REST endpoints, <C>/api/changes</C> included, stay where they are.
                                </Note>
                            </>,
                        ],
                        ['Scheme / port', <Mono key="port">{`${connection.scheme} / ${connection.port}`}</Mono>],
                        [
                            <C key="ws">wsPath</C>,
                            connection.has_path ? (
                                <>
                                    <Mono>{connection.ws_path}</Mono>
                                    <Note>
                                        A path prefix is in play here: only this prefix is proxied through to Reverb, so{' '}
                                        <C>wsPath</C> has to be set on the client.
                                    </Note>
                                </>
                            ) : (
                                <>
                                    <Mono>— none —</Mono>
                                    <Note>
                                        No prefix. The handshake sits at the default <C>/app</C> of its own hostname, so
                                        leave <C>wsPath</C> out entirely — in <C>pusher-js</C> it defaults to the empty
                                        string, and omitting it and passing <C>''</C> are the same thing.
                                    </Note>
                                </>
                            ),
                        ],
                        [
                            'App key',
                            <>
                                <Mono>{connection.key}</Mono>
                                <Note>
                                    Public by design. There is no secret to hand out, because there is nothing to
                                    authenticate: both channels are public and carry only data the REST API serves
                                    without a token.
                                </Note>
                            </>,
                        ],
                        [
                            'Authentication',
                            <>
                                None. No <C>/broadcasting/auth</C> round trip — there are no private or presence
                                channels.
                            </>,
                        ],
                    ]}
                />
            </DocSection>

            <DocSection
                title="Channels"
                lead="There are two. This table is the complete list — if a channel name is not in it, it does not exist, and subscribing to it will succeed and stay silent forever. Country, city, entity and RSVP channels have been discussed and are deliberately not built."
            >
                <DocTable
                    rowHeader
                    columns={['Channel', 'Carries', 'What for']}
                    rows={channels.map((channel) => [
                        <Mono key="n" strong>
                            {channel.name}
                        </Mono>,
                        <span key="e" className="font-mono text-sm">
                            {channel.events}
                        </span>,
                        <span key="p" className="text-ink-muted">
                            {channel.purpose}
                        </span>,
                    ])}
                />
            </DocSection>

            <DocSection
                title="Event names"
                lead={
                    <>
                        An event name is <C>&lt;resource&gt;.&lt;action&gt;</C> — six resources, three actions, eighteen
                        names in total. All eighteen appear on <C>portal</C>; the three <C>meetup-event</C> ones also on{' '}
                        <C>meetup-events</C>.
                    </>
                }
            >
                <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                    {resourceNames.map((resource) => (
                        <li key={resource} className="rounded-plate border border-line bg-surface-raised p-5">
                            <p className="font-mono text-sm font-semibold">{resource}</p>
                            <ul className="mt-2 flex flex-col gap-1 font-mono text-sm text-ink-muted">
                                <li>{resource}.created</li>
                                <li>{resource}.updated</li>
                                <li>{resource}.deleted</li>
                            </ul>
                        </li>
                    ))}
                </ul>
                <Box
                    tone="accent"
                    icon={EllipsisHorizontalCircleIcon}
                    title="The leading dot: where it belongs, and where it does not"
                >
                    <P muted>
                        Laravel examples show event names written with a leading dot, and that trips people up. The dot
                        is <strong className="text-ink">client syntax, not part of the name</strong>: it tells{' '}
                        <C>laravel-echo</C> not to prepend an application namespace, and Echo removes it before
                        subscribing. On the wire the event is called <C>meetup-event.created</C>, full stop.
                    </P>
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <div className="flex min-w-0 flex-col gap-2">
                            <Heading level={4} size="base" className="text-sm font-semibold text-ink-muted">
                                Raw pusher-js — no dot
                            </Heading>
                            <Code label="Raw pusher-js" copy={false}>{`pusher
  .subscribe('meetup-events')
  .bind('meetup-event.created', handler);`}</Code>
                        </div>
                        <div className="flex min-w-0 flex-col gap-2">
                            <Heading level={4} size="base" className="text-sm font-semibold text-ink-muted">
                                laravel-echo — with the dot
                            </Heading>
                            <Code label="laravel-echo" copy={false}>{`Echo
  .channel('meetup-events')
  .listen('.meetup-event.created', handler);`}</Code>
                        </div>
                    </div>
                    <P muted>
                        Both subscribe to the same event. Get it wrong in either direction — a dot passed to{' '}
                        <C>bind()</C>, or none passed to <C>listen()</C> — and you subscribe to a name nobody sends.
                        That succeeds, and then stays silent forever.
                    </P>
                </Box>
            </DocSection>

            <DocSection
                title="The payload contract"
                lead={
                    <>
                        Every event, on either channel, is one envelope. The exact same envelope comes back out of{' '}
                        <C>/api/changes</C> — byte for byte, because it is built once and stored, not rebuilt per
                        transport. <C>data</C> follows the shape of the matching REST resource, so you do not need a
                        second set of types.
                    </>
                }
            >
                <DocTable
                    rowHeader
                    columns={['Field', 'Meaning']}
                    rows={[
                        [
                            'action',
                            <>
                                <C>created</C>, <C>updated</C> or <C>deleted</C>.
                            </>,
                        ],
                        ['resource', `One of ${resourceNames.join(', ')}.`],
                        ['id', 'Primary key of the record that changed.'],
                        [
                            'sequence',
                            <>
                                Strictly increasing, and the cursor you send back as <C>since</C>. Deduplicate on it.
                            </>,
                        ],
                        ['occurred_at', 'ISO 8601, the moment of the change — not the moment of delivery.'],
                        [
                            'api_version',
                            <>
                                The REST API version whose resource shape <C>data</C> follows.
                            </>,
                        ],
                        [
                            'data',
                            <>
                                The complete object, bare — no <C>data</C> wrapper inside. <C>null</C> on <C>deleted</C>
                                , and <C>null</C> when the envelope was too large (see below).
                            </>,
                        ],
                        [
                            'links.self',
                            <>
                                <C>null</C> for four of the six resources. Normal — see the pitfalls below.
                            </>,
                        ],
                        [
                            'previous',
                            <>
                                Only on <C>deleted</C>: the last known identifiers of the record that is gone.
                            </>,
                        ],
                        [
                            'truncated',
                            <>
                                Only present, and only <C>true</C>, when <C>data</C> was dropped for size.
                            </>,
                        ],
                    ].map(([field, meaning]) => [
                        <Mono key="f">{field}</Mono>,
                        <span key="m" className="text-ink-muted">
                            {meaning}
                        </span>,
                    ])}
                />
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
                <Box tone="accent" icon={ScissorsIcon} title={`The ${bytes} byte limit`}>
                    <P muted>
                        Reverb rejects anything above <C>max_request_size</C> ({bytes} bytes) with HTTP 413, so an
                        envelope that would exceed it goes out over the socket as <C>"data": null, "truncated": true</C>{' '}
                        instead of not going out at all. The stored row keeps the complete object: fetch it from{' '}
                        <A href={changesUrl}>/api/changes</A> under the same <C>sequence</C>. Measured against the whole
                        envelope, not just <C>data</C> — a long event description is the usual cause.
                    </P>
                </Box>
            </DocSection>

            <DocSection
                title={
                    <>
                        The <C>/api/changes</C> envelope
                    </>
                }
                lead={
                    <>
                        This is the one endpoint in the API that wraps its list in an object instead of returning a bare
                        array — the cursor has to travel with the answer. The list is called <C>changes</C>, not{' '}
                        <C>data</C>, because every entry already carries a <C>data</C> field of its own.
                    </>
                }
            >
                <div className="flex flex-col gap-2">
                    <Code label="Example /api/changes answer">{envelopeExample}</Code>
                    <P muted className="text-sm">
                        (<C>data</C> shortened here for readability — in the real answer it is the complete object,
                        exactly as in the examples above.)
                    </P>
                </div>
                <DocTable
                    rowHeader
                    columns={['Field', 'Meaning']}
                    rows={[
                        [
                            'changes',
                            <>
                                The entries, ascending by <C>sequence</C>. Same envelope as on the channel.
                            </>,
                        ],
                        [
                            'next_since',
                            <>
                                The cursor for your next call. On an empty page it is the cursor you sent, not{' '}
                                <C>null</C> — so a quiet minute does not rewind you to the beginning.
                            </>,
                        ],
                        [
                            'has_more',
                            <>
                                <C>true</C> when <C>limit</C> cut the page off. Keep calling until it is <C>false</C>.
                            </>,
                        ],
                        [
                            'cursor_expired',
                            <>
                                Present in every answer, including as <C>false</C>. On <C>true</C>, your cache is
                                incomplete — see the pitfalls below.
                            </>,
                        ],
                    ].map(([field, meaning]) => [
                        <Mono key="f">{field}</Mono>,
                        <span key="m" className="text-ink-muted">
                            {meaning}
                        </span>,
                    ])}
                />
                <div className="flex flex-col gap-3">
                    <Heading level={3} size="lg" className="text-lg font-semibold">
                        The cursor loop
                    </Heading>
                    <P muted>
                        <C>since</C> → read <C>next_since</C> → send it back as <C>since</C>. That is the whole
                        protocol. The cursor is exclusive: you never receive the entry you named again.
                    </P>
                    <Code label="Cursor loop with curl">{`# First call ever — no cursor. You get the newest 100 entries (limit, max 1000)
# just to pick up a starting point, and has_more is false.
curl '${changesUrl}?limit=1'
# → { "changes": [ … ], "next_since": 90413, "has_more": false, "cursor_expired": false }
# Every call after that: send back what you were given.
curl '${changesUrl}?since=90413'
# Only interested in dates? Filter — repeatable or comma separated.
curl '${changesUrl}?since=90413&resource=meetup-event,meetup'
# A timestamp works as a cursor too, for a consumer that only knows when it last synced.
curl '${changesUrl}?since=2026-08-23T16:00:00%2B00:00'`}</Code>
                </div>
            </DocSection>

            <DocSection
                title="A working TypeScript client"
                lead={
                    <>
                        Both halves in one file: subscribe to the channel, and catch up over <C>/api/changes</C> on
                        every <C>connected</C>. The only dependency is <C>pusher-js</C> — Reverb speaks the Pusher
                        protocol, so no Laravel-specific client is needed.
                    </>
                }
            >
                <Code label="TypeScript client">
                    {websocketClient(connection, changesUrl, maxBroadcastBytes, pruneDays)}
                </Code>
            </DocSection>

            <DocSection
                title="Four things that go wrong"
                lead="None of these produce an error message. That is what they have in common, and why they are listed here rather than left to be discovered."
            >
                <div className="flex flex-col gap-4">
                    {pitfalls(pruneDays).map((pitfall) => (
                        <Box key={pitfall.title} tone="accent" icon={pitfall.icon} title={<Fmt>{pitfall.title}</Fmt>}>
                            <P muted>
                                <Fmt>{pitfall.body}</Fmt>
                            </P>
                        </Box>
                    ))}
                </div>
            </DocSection>

            <DocSection
                title="Six gaps, accepted on purpose"
                lead={
                    <>
                        None of these are oversights and none are on a roadmap. They are the price of a transport that
                        is this simple, and they are listed so you can decide whether it is a price you can pay. Every
                        one of them is survivable in the same way: <C>/api/changes</C>.
                    </>
                }
            >
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    {gaps.map((gap) => (
                        <Box key={gap.title} icon={MinusCircleIcon} title={<Fmt>{gap.title}</Fmt>}>
                            <P muted>
                                {gap.body.split('/docs/webhooks').map((part, index) => (
                                    <Fragment key={index}>
                                        {index > 0 ? <A href={webhooksUrl}>/docs/webhooks</A> : null}
                                        <Fmt>{part}</Fmt>
                                    </Fragment>
                                ))}
                            </P>
                        </Box>
                    ))}
                </div>
            </DocSection>

            <DocSection title="Operations">
                <div className="flex flex-col gap-4">
                    <Box tone="accent" icon={ArrowPathRoundedSquareIcon} title="Every deploy drops every connection">
                        <P muted>
                            The server is restarted as part of the deploy, and the restart has no graceful drain: all
                            sockets close at once, without a goodbye frame. That is normal and it happens whenever the
                            portal ships. Plan for reconnect with backoff — and for the catch-up over{' '}
                            <C>/api/changes</C> that follows it, because the changes made during the restart window were
                            not kept for you.
                        </P>
                    </Box>
                    <Box tone="accent" icon={ChatBubbleLeftRightIcon} title="Missing a channel you need?">
                        <P muted>
                            Country-scoped, city-scoped and per-entity channels are designed but not built, because a
                            published channel name is a contract whose breach is silent at the subscriber. They get
                            built when a consumer asks for them by name — say so on{' '}
                            <A href="https://github.com/HolgerHatGarKeineNode/einundzwanzig-app/issues/29" external>
                                issue #29
                            </A>
                            .
                        </P>
                    </Box>
                </div>
            </DocSection>
        </DocsLayout>
    );
}

const channels = [
    {
        name: 'portal',
        events: 'every event of every resource',
        purpose:
            'The firehose: one subscription, one handler, all six resources. This is the "clear caches instantly" case.',
    },
    {
        name: 'meetup-events',
        events: 'meetup-event.created · meetup-event.updated · meetup-event.deleted',
        purpose:
            'Meetup dates only. Nothing else is ever published here — no cities, no courses, not even the meetup that owns the date.',
    },
];

const payloadExamples = [
    {
        title: 'meetup-event.created',
        note: 'A new meetup date. `data` is the complete object in the shape of the REST resource — `MeetupEventResource`, the same one `GET /api/my-meetup-events` and `GET /api/changes` carry — with no `data` wrapper inside, because the REST API does not use one either. It is NOT the shape of the public list `GET /api/meetup-events`: that one is hand-built for the map clients, spells `start` as `2026-09-16 17:00`, carries no timestamps and no recurrence fields, and adds `attendees` and the `meetup.*` keys.',
        json: `{
  "action": "created",
  "resource": "meetup-event",
  "id": 1234,
  "sequence": 90412,
  "occurred_at": "2026-08-23T16:23:11+00:00",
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
    "osm_type": null,
    "osm_id": null,
    "osm_name": null,
    "osm_address": null,
    "osm_lat": null,
    "osm_lon": null,
    "description": "Offener Abend, jeder ist willkommen.",
    "link": "https://example.org/stammtisch",
    "links": [
      {"url": "https://example.org/stammtisch", "label": null},
      {"url": "https://t.me/stammtisch", "label": "Telegram"}
    ],
    "tags": [],
    "recurrence_type": null,
    "recurrence_day_of_week": null,
    "recurrence_day_position": null,
    "recurrence_interval": 1,
    "recurrence_end_date": null,
    "recurrence_end_date_iso": null,
    "created_by": 3,
    "created_at": "2026-08-23T16:23:11.000000Z",
    "created_at_iso": "2026-08-23T16:23:11+00:00",
    "updated_at": "2026-08-23T16:23:11.000000Z",
    "updated_at_iso": "2026-08-23T16:23:11+00:00"
  },
  "links": {
    "self": null
  }
}`,
    },
    {
        title: 'meetup.updated — the second event of the same write',
        note: 'Immediately after the date above, sequence 90413 carries the meetup itself: creating a date flipped `is_active` and `last_event_at`. Two records changed, so two entries. Look at `sequence` — it is one higher, not a repeat.',
        json: `{
  "action": "updated",
  "resource": "meetup",
  "id": 77,
  "sequence": 90413,
  "occurred_at": "2026-08-23T16:23:11+00:00",
  "api_version": "2.0.0",
  "data": {
    "id": 77,
    "name": "Bitcoin Meetup Dortmund",
    "slug": "bitcoin-meetup-dortmund",
    "city_id": 12,
    "intro": "Jeden dritten Donnerstag.",
    "telegram_link": "https://t.me/dortmund_btc",
    "webpage": "https://dortmund.einundzwanzig.space",
    "twitter_username": null,
    "matrix_group": null,
    "nostr": null,
    "simplex": null,
    "signal": null,
    "community": "einundzwanzig",
    "visible_on_map": 1,
    "is_active": true,
    "rsvp_enabled": true,
    "attendees_public": true,
    "nostr_publishing_enabled": false,
    "logo": "https://portal.einundzwanzig.space/img/domains/twenty-one.png",
    "last_event_at": "2026-09-18T18:00:00.000000Z",
    "last_event_at_iso": "2026-09-18T18:00:00+00:00",
    "created_by": 3,
    "created_at": "2024-02-01T09:12:00.000000Z",
    "created_at_iso": "2024-02-01T09:12:00+00:00",
    "updated_at": "2026-08-23T16:23:11.000000Z",
    "updated_at_iso": "2026-08-23T16:23:11+00:00"
  },
  "links": {
    "self": null
  }
}`,
    },
    {
        title: 'meetup-event.deleted',
        note: '`data` is null — the record is gone, and no model in this application uses soft deletes. What you get instead is `previous`: the last known identifiers, enough to invalidate a cache entry by hand. This is the one event you cannot reconstruct from anywhere else.',
        json: `{
  "action": "deleted",
  "resource": "meetup-event",
  "id": 1234,
  "sequence": 90598,
  "occurred_at": "2026-08-24T08:02:44+00:00",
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

const envelopeExample = `{
  "changes": [
    {
      "action": "created",
      "resource": "meetup-event",
      "id": 1234,
      "sequence": 90412,
      "occurred_at": "2026-08-23T16:23:11+00:00",
      "api_version": "2.0.0",
      "data": { "id": 1234, "meetup_id": 77, "title": "Bitcoin-Stammtisch #42" },
      "links": { "self": null }
    },
    {
      "action": "updated",
      "resource": "meetup",
      "id": 77,
      "sequence": 90413,
      "occurred_at": "2026-08-23T16:23:11+00:00",
      "api_version": "2.0.0",
      "data": { "id": 77, "name": "Bitcoin Meetup Dortmund", "is_active": true },
      "links": { "self": null }
    }
  ],
  "next_since": 90413,
  "has_more": false,
  "cursor_expired": false
}`;

function pitfalls(pruneDays: number) {
    return [
        {
            icon: Square2StackIcon,
            title: 'One write can produce two events. That is not a double send.',
            body: 'Saving a meetup date recalculates the activity state of the meetup that owns it. If `is_active` or `last_event_at` change with it, a second entry goes out for the `meetup` resource — right after the `meetup-event` one, with the next sequence number. Both are real changes to two different records, and both are what keeps a cached meetup list from quietly going stale on exactly those two fields. This happens on the channel and in `/api/changes` alike, because both read the same row. The rule is "one entry per changed record", never "one entry per request".',
        },
        {
            icon: ClockIcon,
            title: '`cursor_expired: true` means your cache is wrong, not that nothing happened.',
            body: `The change log is pruned after ${pruneDays} days, which makes ${pruneDays} days a cursor expiry date. If you send a cursor older than the oldest row still on file, the endpoint cannot hand out what happened in between — deletions above all, because no model uses soft deletes and there is nowhere else to learn about them. The field is \`true\` exactly then, and present as \`false\` in every other answer, so you can read it without checking whether it exists. On \`true\`: read the regular endpoints in full, drop whatever is no longer in them, and then continue with the \`next_since\` of that same answer — not with your old cursor, and not with the \`next_since\` of a later call.`,
        },
        {
            icon: LinkSlashIcon,
            title: '`links.self` is null for four of the six resources. Nothing is broken.',
            body: 'Only `course` and `lecturer` have a public show endpoint today, so only they get a link. For `meetup`, `meetup-event`, `city` and `course-event` the field is `null` on purpose — a URL that answers 404 would be worse than an honest null. You do not need it: `data` already carries the complete object, which is the whole point of the payload. If you do need to re-fetch, `/api/changes` is the way.',
        },
        {
            icon: ExclamationTriangleIcon,
            title: 'A rejected origin looks exactly like success.',
            body: 'The WebSocket handshake completes with HTTP 101 and only then does the server send a frame with `code 4009, "Origin not allowed"`. A client that checks the status code and nothing else believes it is connected and stays silent forever — the same failure class as subscribing to a channel that does not exist. Bind the connection `error` event and log the code. (Today `allowed_origins` is `*`, measured and decided: a concrete list rejects every client that sends no `Origin` header at all, which is precisely what a server-side consumer does.)',
        },
    ];
}

const gaps = [
    {
        title: 'No delivery guarantee',
        body: 'Anything that happens while you are not connected is not kept for you. There is no offline queue and no per-consumer state — the server does not know you exist. `/api/changes` is the replacement, and it is the reason the socket is allowed to be this simple.',
    },
    {
        title: 'No retry — a single failed broadcast loses the event on the channel for good',
        body: 'The queue that carries a broadcast from the application to Reverb runs with `tries = 1`. One failed attempt and the event is gone from the channel — no second attempt, no dead-letter entry you could replay. The row in the change log is written before the broadcast is even attempted and survives it, so `/api/changes` still has the change. That is not a nice-to-have fallback: for this class of failure it is the only copy.',
    },
    {
        title: 'No replay in the protocol',
        body: 'Pusher-protocol channels have no "give me what I missed". You cannot ask the socket for sequence 90412. `/api/changes?since=90411` can.',
    },
    {
        title: 'No per-message signature',
        body: 'Messages are not signed. Authenticity rests on TLS and the hostname you connected to, nothing else. `REVERB_APP_SECRET` protects the path from the application to Reverb — it says nothing about the message you receive.',
    },
    {
        title: 'No guaranteed ordering across reconnects',
        body: 'Within one connection events arrive in the order they were sent. Across a reconnect nothing is promised. `sequence` is strictly increasing and gap-free at the source, so a gap you can see is a gap you can fix — sort by it, deduplicate by it, and use it as the cursor.',
    },
    {
        title: 'No Pusher webhooks — but HTTP webhooks exist now',
        body: "Reverb does not implement the Pusher webhook API (laravel/reverb#64 was closed without an implementation), so nothing here notifies you about connections, subscriptions or channel occupancy. Outbound HTTP webhooks for resource changes are a different thing, and they are built: a signed POST to a URL you register, retried on a backoff schedule, carrying the same envelope this page describes. See /docs/webhooks. This gap is about Reverb's own connection lifecycle, not about resource changes.",
    },
];

// The two client samples of the old docs pages, generated from their PHP heredocs so every byte, blank line and
// comment stays as it was. Values the server configures are passed in, as the old `#[Computed]` methods read them.

type Connection = { scheme: string; host: string; port: number; has_path: boolean; ws_path: string; key: string };

export function websocketClient(
    connection: Connection,
    changesUrl: string,
    maxBytes: number,
    pruneDays: number,
): string {
    const forceTls = connection.scheme === 'wss' ? 'true' : 'false';
    const wsPathConst = connection.has_path
        ? `\nconst WS_PATH = '${connection.ws_path}';   // the proxy only forwards this prefix`
        : '';
    const wsPathOption = connection.has_path ? '\n  wsPath: WS_PATH,' : '';

    return `// npm i pusher-js
//
// One file, both halves: the socket delivers changes while you are connected,
// and /api/changes closes the gap of everything you missed while you were not.
// Neither half is optional. The socket has no delivery guarantee.

import Pusher from 'pusher-js';

const WS_HOST = '${connection.host}';
const APP_KEY = '${connection.key}';${wsPathConst}
const CHANGES = '${changesUrl}';

type Change = {
  action: 'created' | 'updated' | 'deleted';
  resource: 'meetup' | 'meetup-event' | 'city' | 'course' | 'course-event' | 'lecturer';
  id: number;
  sequence: number;
  occurred_at: string;
  api_version: string;
  data: Record<string, unknown> | null;
  links: { self: string | null };
  previous?: Record<string, unknown>;
  truncated?: boolean;
};

type ChangesResponse = {
  changes: Change[];
  next_since: number | null;
  has_more: boolean;
  cursor_expired: boolean;
};

// Persist this. A cursor that only lives in memory is no cursor at all:
// after a restart you cannot tell "nothing happened" from "I missed a deletion".
let cursor: number | null = loadCursor();

function loadCursor(): number | null {
  // Replace with your own storage (file, Redis, a column — anything that survives).
  return null;
}

function saveCursor(value: number | null): void {
  cursor = value;
}

function apply(change: Change): void {
  // Idempotent, please: the same sequence may arrive twice — once over the
  // socket, once again through the catch-up below. Deduplicate on \`sequence\`.
  console.log(change.sequence, change.action, change.resource, change.id);
}

/** Drain /api/changes from the stored cursor until there is nothing left. */
async function catchUp(): Promise<void> {
  for (;;) {
    const url = new URL(CHANGES);
    if (cursor !== null) {
      url.searchParams.set('since', String(cursor));
    }
    url.searchParams.set('limit', '1000');

    const response = await fetch(url, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
      throw new Error(\`/api/changes returned \${response.status}\`);
    }

    const page = (await response.json()) as ChangesResponse;

    if (page.cursor_expired) {
      // Your cursor is older than the oldest row still on file (${pruneDays}-day prune).
      // Changes happened that this endpoint can no longer hand out — deletions
      // above all. Re-read the regular endpoints in full, then continue from the
      // next_since OF THIS VERY ANSWER, not from the old cursor.
      await fullResync();
      saveCursor(page.next_since);
      return;
    }

    page.changes.forEach(apply);
    saveCursor(page.next_since);

    if (!page.has_more) {
      return;
    }
  }
}

async function fullResync(): Promise<void> {
  // GET /api/meetups, /api/meetup-events, /api/cities, /api/courses,
  // /api/course-events, /api/lecturers — and drop whatever is no longer in them.
}

const pusher = new Pusher(APP_KEY, {
  wsHost: WS_HOST,${wsPathOption}
  wsPort: ${connection.port},
  wssPort: ${connection.port},
  forceTLS: ${forceTls},
  enabledTransports: ['ws', 'wss'],
  disableStats: true,
  // No \`cluster\`: pusher-js only needs one when it has to resolve the host itself.
});

// A rejected origin still completes the handshake with HTTP 101. The refusal
// arrives afterwards, as a frame with code 4009. Bind this, or you will sit on a
// socket you believe is connected and stay silent forever.
pusher.connection.bind('error', (error: any) => {
  const code = error?.error?.data?.code ?? error?.data?.code;
  console.error('reverb connection error', code, error);
});

pusher.connection.bind('state_change', (states: { previous: string; current: string }) => {
  console.log('reverb', states.previous, '->', states.current);
});

// Every reconnect — not just the first connect — has to be followed by a
// catch-up. Whatever happened while the socket was down was never queued.
pusher.connection.bind('connected', () => {
  catchUp().catch((error) => console.error('catch-up failed', error));
});

// The firehose. Subscribe to \`meetup-events\` instead if you only care about dates.
const portal = pusher.subscribe('portal');

// With raw pusher-js you bind the name that is actually on the wire — no leading
// dot. (With laravel-echo you would write .listen('.meetup-event.created'): that
// dot is Echo's "no namespace" marker, Echo strips it and subscribes to the very
// same name.) A name that never matches is silent, exactly like a channel that
// does not exist.
for (const resource of ['meetup', 'meetup-event', 'city', 'course', 'course-event', 'lecturer']) {
  for (const action of ['created', 'updated', 'deleted']) {
    portal.bind(\`\${resource}.\${action}\`, (change: Change) => {
      if (change.truncated) {
        // Over ${maxBytes} bytes: \`data\` was dropped for this hop.
        // The complete object is in /api/changes under the same sequence.
        catchUp().catch((error) => console.error('catch-up failed', error));
        return;
      }
      apply(change);
    });
  }
}`;
}

export function webhookReceiver(
    resources: string[],
    changesUrl: string,
    timeoutSeconds: number,
    autoDisableAfter: number,
): string {
    const resourceUnion = `'${resources.join("' | '")}'`;
    const resourceList = resources.join(',');

    return `// No dependencies: node:crypto is built in (Node 18+, Bun, Deno).
//
// Two rules decide whether this works at all, and getting either wrong fails
// in the same silent way — every delivery looks forged:
//
//   1. Verify the RAW body, exactly as it arrived. Parse-and-re-serialise
//      changes bytes (key order, spacing, escaped slashes, unicode) and the
//      HMAC will not match. We send with unescaped slashes and unescaped
//      unicode, and you must not rely on that either — do not re-encode.
//   2. Compare in constant time. \`===\` on two hex strings gives away how many
//      characters matched.

import { createHmac, timingSafeEqual } from 'node:crypto';

// Your own secret manager or env var. Never in the repository, never in a log
// line. If it leaks, delete the subscription and create a new one — there is
// no in-place rotation.
const SECRET = process.env.PORTAL_WEBHOOK_SECRET!;

// How old a delivery attempt may be. Replay protection, not clock tolerance:
// the timestamp is the moment of the attempt, so a retry brings a fresh one.
const MAX_AGE_SECONDS = 300;

export type PortalEnvelope = {
  action: 'created' | 'updated' | 'deleted';
  resource: ${resourceUnion};
  id: number;
  sequence: number;
  occurred_at: string;
  api_version: string;
  data: Record<string, unknown> | null;   // null on \`deleted\`
  links: { self: string | null };
  previous?: Record<string, unknown>;     // only on \`deleted\`
};

/** Throws unless the signature, the timestamp and the body all check out. */
export function verifyPortalWebhook(
  rawBody: Buffer,
  headers: { 'x-portal-timestamp'?: string; 'x-portal-signature'?: string },
): PortalEnvelope {
  const timestamp = headers['x-portal-timestamp'];
  const signature = headers['x-portal-signature'];

  if (!timestamp || !signature) {
    throw new Error('portal webhook: signature headers missing');
  }

  const age = Math.abs(Math.floor(Date.now() / 1000) - Number(timestamp));
  if (!Number.isFinite(age) || age > MAX_AGE_SECONDS) {
    throw new Error('portal webhook: stale timestamp');
  }

  // Lowercase hex over \`<timestamp>.<rawBody>\`, no \`sha256=\` prefix.
  const expected = createHmac('sha256', SECRET)
    .update(timestamp + '.')
    .update(rawBody)
    .digest('hex');

  const a = Buffer.from(expected, 'utf8');
  const b = Buffer.from(signature, 'utf8');

  // timingSafeEqual throws on different lengths, so check that first — and
  // check it on the buffers, not with a \`===\` shortcut on the strings.
  if (a.length !== b.length || !timingSafeEqual(a, b)) {
    throw new Error('portal webhook: bad signature');
  }

  return JSON.parse(rawBody.toString('utf8')) as PortalEnvelope;
}

// ---------------------------------------------------------------------------
// Your side of the deal: one number to persist and five functions to write
// ---------------------------------------------------------------------------

// The highest \`sequence\` you have applied. Load it from your own storage at
// boot: in memory it is worthless, because after a restart you cannot tell
// "nothing happened" from "I missed a deletion".
let lastSequence = 0;

declare function alreadyHandled(deliveryId: string): Promise<boolean>;
declare function remember(deliveryId: string): Promise<void>;
declare function upsert(resource: string, data: Record<string, unknown>): Promise<void>;
declare function dropFromCache(resource: string, id: number): Promise<void>;
declare function fullResync(): Promise<void>;

// ---------------------------------------------------------------------------
// A receiver, with the three things that are easy to get wrong
// ---------------------------------------------------------------------------

import express from 'express';

const app = express();

// express.raw, NOT express.json: express.json() consumes the stream and leaves
// you nothing to verify. Same trap everywhere — Next.js route handler:
// \`const rawBody = Buffer.from(await request.text())\`.
app.post('/portal-webhook', express.raw({ type: '*/*' }), async (req, res) => {
  let change: PortalEnvelope;

  try {
    change = verifyPortalWebhook(req.body as Buffer, req.headers as any);
  } catch (error) {
    // 4xx: we will retry, but a wrong secret will not fix itself.
    return res.sendStatus(400);
  }

  const deliveryId = req.header('x-portal-delivery')!;

  // At-least-once. The same delivery id comes back on every retry, and the
  // same \`sequence\` can also reach you through /api/changes. Either is an
  // idempotency key; persist it, a Set in memory forgets on restart.
  if (await alreadyHandled(deliveryId)) {
    return res.sendStatus(200);
  }

  // Answer FIRST, work afterwards. Anything but 2xx within ${timeoutSeconds} s counts as a
  // failure, and ${autoDisableAfter} failed deliveries in a row disable the subscription.
  res.sendStatus(200);

  await remember(deliveryId);
  await apply(change);
});

async function apply(change: PortalEnvelope): Promise<void> {
  if (change.action === 'deleted') {
    // \`data\` is null here. The identifiers are in \`previous\`.
    await dropFromCache(change.resource, change.id);
  } else {
    await upsert(change.resource, change.data!);
  }

  // Ordering is not guaranteed across retries: a delivery that failed twice
  // can land after a newer one. Sort by \`sequence\`, and treat a gap as
  // "something did not arrive" rather than "nothing happened".
  if (lastSequence > 0 && change.sequence > lastSequence + 1) {
    await catchUp(lastSequence);
  }

  lastSequence = Math.max(lastSequence, change.sequence);
}

/** The gap closer. Also the only way back in after a pause or an outage. */
async function catchUp(since: number): Promise<void> {
  const url = new URL('${changesUrl}');
  url.searchParams.set('since', String(since));
  url.searchParams.set('resource', '${resourceList}');

  const page = await fetch(url, { headers: { Accept: 'application/json' } });
  const body = await page.json();

  if (body.cursor_expired) {
    // Your cursor is older than the oldest row still on file. Re-read the
    // regular endpoints in full, then continue from the next_since OF THIS
    // VERY ANSWER.
    await fullResync();
  }

  for (const change of body.changes) {
    await apply(change);
  }

  if (body.has_more) {
    await catchUp(body.next_since);
  }
}`;
}

export function webhookRegistration(url: string, resourceNames: string[]): string {
    const resources = resourceNames.join('", "');

    return `# 1 — register. The token is a personal access token from Settings -> API Tokens.
curl -X POST '${url}' \\
  -H 'Authorization: Bearer <your-token>' \\
  -H 'Content-Type: application/json' \\
  -H 'Accept: application/json' \\
  -d '{"url": "https://example.org/portal-webhook", "resources": ["${resources}"]}'

# 2 — list your subscriptions (no secret in here, see below).
curl '${url}' -H 'Authorization: Bearer <your-token>' -H 'Accept: application/json'

# 3 — pause, resume, or move the endpoint. Resuming a subscription we
#     auto-disabled also clears its failure count.
curl -X PATCH '${url}/1' \\
  -H 'Authorization: Bearer <your-token>' \\
  -H 'Content-Type: application/json' \\
  -d '{"active": false}'

# 4 — delete. Also the way to change the secret: there is no rotation in place.
curl -X DELETE '${url}/1' -H 'Authorization: Bearer <your-token>'`;
}

export function webhookRegistrationResponse(resourceNames: string[], requiresApproval: boolean): string {
    const resources = resourceNames.join('", "');
    const status = requiresApproval ? 'pending' : 'active';

    return `HTTP/1.1 201 Created

{
  "data": {
    "id": 1,
    "url": "https://example.org/portal-webhook",
    "resources": ["${resources}"],
    "reveal_secret": false,
    "status": "${status}",
    "active": true,
    "consecutive_failures": 0,
    "disabled_at": null,
    "created_at": "2026-09-03T17:25:00+00:00",
    "secret": "9f2c…  <- the only time you will see this"
  }
}`;
}

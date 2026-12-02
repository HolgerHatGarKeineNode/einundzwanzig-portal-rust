/**
 * Handler contract for `Docs/Websockets` and `Docs/Webhooks`, derived from the old `livewire/docs/*.blade.php`.
 * The prose, tables and code samples live in the page components; the server only passes the values the old
 * `#[Computed]` methods read from config and routes, so the text cannot drift from the running installation.
 */

import type { PageProps } from './shared';

export type DocsWebsocketsProps = PageProps<{
    connection: {
        scheme: string;
        host: string;
        port: number;
        /** A path in front of `/app/{key}`, behind a reverse proxy. */
        has_path: boolean;
        ws_path: string;
        /** The public Reverb app key; `{REVERB_APP_KEY}` when unset. */
        key: string;
        /** The full connection URL. */
        url: string;
        /** False while broadcasting is not switched on for this installation. */
        published: boolean;
    };
    /** `route('api.changes.index')`. */
    changesUrl: string;
    /** Reverb's size limit; envelopes above it travel with `truncated: true`. */
    maxBroadcastBytes: number;
    /** `einundzwanzig.change_log.prune_days`. */
    pruneDays: number;
    /** The six resource names of the change log, in order. */
    resourceNames: string[];
    apiReferenceUrl: string;
    webhooksUrl: string;
}>;

export type DocsWebhooksProps = PageProps<{
    /** `route('api.webhook-subscriptions.index')`. */
    subscriptionsUrl: string;
    changesUrl: string;
    /** `einundzwanzig.webhooks.allowed_resources`. */
    resources: string[];
    timeoutSeconds: number;
    autoDisableAfter: number;
    requiresApproval: boolean;
    pruneDays: number;
    /** `einundzwanzig.webhooks.backoff_seconds`; the page builds the retry table from it. */
    backoffSeconds: number[];
    /** `einundzwanzig.webhooks.contact_npub`; null hides the Nostr DM links. */
    contactNpub: string | null;
    apiReferenceUrl: string;
    websocketsUrl: string;
}>;

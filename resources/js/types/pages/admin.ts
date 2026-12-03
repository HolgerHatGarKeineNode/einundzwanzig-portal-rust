import type { LocalMoment, PageProps } from './shared';

/** Why an approved subscription still receives nothing. */
export type WebhookBlock = {
    label: string;
    explanation: string;
    color: 'zinc' | 'red';
};

export type AdminWebhookRow = {
    id: number;
    url: string;
    owner: string;
    resources: string[];
    requestedAt: LocalMoment | null;
    blocked: WebhookBlock | null;
    /** `POST` approves, `DELETE` withdraws the approval. */
    approvalUrl: string;
    /** `POST` rejects a pending request. */
    rejectionUrl: string;
};

/** `admin.webhooks`: the board's queue of webhook subscriptions. */
export type AdminWebhooksProps = PageProps<{
    pending: AdminWebhookRow[];
    approved: AdminWebhookRow[];
}>;

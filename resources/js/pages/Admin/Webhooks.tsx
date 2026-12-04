import { Button, Heading, Text } from '@fluxui-dev/react';
import { router } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { StatusBadge } from '@/components/portal/status-badge';
import { Callout } from '@/components/portal/callout';
import { PlateHeader } from '@/components/plate';
import { EmptyState } from '@/components/portal/empty-state';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { AdminWebhookRow, AdminWebhooksProps } from '@/types/pages/admin';

/** `admin.webhooks`: new webhook subscriptions stay inactive until a board member approves them here. */
export default function AdminWebhooks({ seo, pending, approved }: AdminWebhooksProps) {
    const { t } = useTranslator();
    const { status } = useShared();
    const [busy, setBusy] = useState<string | null>(null);
    const send = (key: string, method: 'post' | 'delete', url: string) =>
        router.visit(url, {
            method,
            preserveScroll: true,
            onStart: () => setBusy(key),
            onFinish: () => setBusy(null),
        });

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <PlateHeader
                    domain="board"
                    title={t('Webhook-Freigaben')}
                    description={t(
                        'Neue Webhook-Subscriptions bleiben inaktiv, bis ein Vorstandsmitglied sie hier freischaltet.',
                    )}
                />
                {status ? <Callout variant="success">{status}</Callout> : null}

                <section className="flex flex-col gap-4">
                    <Heading level={2} size="lg">
                        {t('Wartet auf Freigabe (:count)', { count: pending.length })}
                    </Heading>
                    {pending.length === 0 ? (
                        <EmptyState data-testid="admin-webhooks-pending-empty">
                            {t('Keine offenen Anfragen.')}
                        </EmptyState>
                    ) : (
                        <ul className="flex flex-col gap-4" data-testid="admin-webhooks-pending-list">
                            {pending.map((subscription) => (
                                <Row
                                    key={subscription.id}
                                    subscription={subscription}
                                    details={
                                        subscription.requestedAt !== null ? (
                                            <Detail>
                                                {t('Angefragt am :date', {
                                                    date: asDateTime(subscription.requestedAt),
                                                })}
                                            </Detail>
                                        ) : null
                                    }
                                    actions={
                                        <>
                                            <Button
                                                variant="primary"
                                                size="sm"
                                                disabled={busy === `approve-${subscription.id}`}
                                                onClick={() =>
                                                    send(`approve-${subscription.id}`, 'post', subscription.approvalUrl)
                                                }
                                                data-testid={`approve-${subscription.id}`}
                                            >
                                                {t('Freigeben')}
                                            </Button>
                                            <Button
                                                variant="danger"
                                                size="sm"
                                                disabled={busy === `reject-${subscription.id}`}
                                                onClick={() => {
                                                    const question = t(
                                                        'Diese Anfrage ablehnen? Die Ablehnung lässt sich hier nicht wieder aufheben.',
                                                    );
                                                    if (window.confirm(question))
                                                        send(
                                                            `reject-${subscription.id}`,
                                                            'post',
                                                            subscription.rejectionUrl,
                                                        );
                                                }}
                                                data-testid={`reject-${subscription.id}`}
                                            >
                                                {t('Ablehnen')}
                                            </Button>
                                        </>
                                    }
                                />
                            ))}
                        </ul>
                    )}
                </section>

                <section className="flex flex-col gap-4">
                    <Heading level={2} size="lg">
                        {t('Freigeschaltet (:count)', { count: approved.length })}
                    </Heading>
                    {approved.length === 0 ? (
                        <EmptyState>{t('Noch keine Subscription freigeschaltet.')}</EmptyState>
                    ) : (
                        <ul className="flex flex-col gap-4" data-testid="admin-webhooks-approved-list">
                            {approved.map((subscription) => (
                                <Row
                                    key={subscription.id}
                                    subscription={subscription}
                                    infoTestId={`admin-webhooks-approved-info-${subscription.id}`}
                                    details={
                                        subscription.blocked !== null ? (
                                            <div
                                                className="mt-2 flex flex-wrap items-baseline gap-x-2 gap-y-1"
                                                data-testid={`admin-webhooks-blocked-${subscription.id}`}
                                            >
                                                <StatusBadge
                                                    size="sm"
                                                    tone={subscription.blocked.color === 'red' ? 'danger' : 'neutral'}
                                                >
                                                    {subscription.blocked.label}
                                                </StatusBadge>
                                                <Text className="min-w-0 text-ink-muted">
                                                    {subscription.blocked.explanation}
                                                </Text>
                                            </div>
                                        ) : null
                                    }
                                    actions={
                                        <Button
                                            variant="danger"
                                            size="sm"
                                            disabled={busy === `revoke-${subscription.id}`}
                                            onClick={() =>
                                                send(`revoke-${subscription.id}`, 'delete', subscription.approvalUrl)
                                            }
                                            data-testid={`revoke-${subscription.id}`}
                                        >
                                            {t('Zurückziehen')}
                                        </Button>
                                    }
                                />
                            ))}
                        </ul>
                    )}
                </section>
            </div>
        </PublicPage>
    );
}

function Row({
    subscription,
    details,
    actions,
    infoTestId,
}: {
    subscription: AdminWebhookRow;
    details: ReactNode;
    actions: ReactNode;
    infoTestId?: string;
}) {
    const { t } = useTranslator();
    return (
        <li className="flex items-start justify-between gap-4 rounded-plate border border-line bg-surface-raised p-4">
            <div className="min-w-0" data-testid={infoTestId}>
                <p className="truncate font-mono text-sm text-ink">{subscription.url}</p>
                <Detail>{`${t('Besitzer')}: ${subscription.owner}`}</Detail>
                <Detail>{subscription.resources.join(', ')}</Detail>
                {details}
            </div>
            <div className="flex shrink-0 items-center gap-2">{actions}</div>
        </li>
    );
}

function Detail({ children }: { children: ReactNode }) {
    return <p className="mt-1 text-xs text-ink-muted">{children}</p>;
}

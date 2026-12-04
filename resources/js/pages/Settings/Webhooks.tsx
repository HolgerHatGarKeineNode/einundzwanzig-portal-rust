import { Button, Checkbox, Heading, Input, Link, Switch, Text, Tooltip } from '@fluxui-dev/react';
import { PauseIcon, PencilIcon, PlayIcon, PlusIcon, TrashIcon } from '@fluxui-dev/react/icons';
import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { StatusBadge, type StatusTone } from '@/components/portal/status-badge';
import { Callout } from '@/components/portal/callout';
import { CopyCode } from '@/components/portal/copy-code';
import { EmptyState } from '@/components/portal/empty-state';
import { SettingsPage } from '@/layouts/settings-page';
import { type Translate, useTranslator } from '@/lib/translation';
import type { SettingsWebhooksProps, WebhookStatus, WebhookSubscriptionRow } from '@/types/pages/settings';

const resourceLabel = (resource: string, t: Translate) =>
    ({ meetup: t('Meetup'), 'meetup-event': t('Meetup-Termin') })[resource] ?? resource;

// Blue for "waiting" keeps it apart from lime "active" under red-green deficiency (measured in the PHP app).
const statusBadge = (t: Translate): Record<WebhookStatus, { label: string; tone: StatusTone }> => ({
    active: { label: t('Aktiv'), tone: 'success' },
    paused: { label: t('Pausiert'), tone: 'neutral' },
    disabled: { label: t('Deaktiviert'), tone: 'danger' },
    rejected: { label: t('Abgelehnt'), tone: 'danger' },
    pending: { label: t('Wartet auf Freigabe'), tone: 'warn' },
});

/** `settings.webhooks`: the user's own outbound webhooks; a new secret is shown once unless kept readable. */
export default function Webhooks({
    seo,
    nav,
    subscriptions,
    allowedResources,
    storeUrl,
    contactNpub,
}: SettingsWebhooksProps) {
    const { t } = useTranslator();
    const form = useForm({ url: '', resources: [] as string[], reveal_secret: false });
    const { plainTextSecret } = usePage().flash;
    const [dismissed, setDismissed] = useState<unknown>(null);
    const [editing, setEditing] = useState<number | null>(null);
    const errors = form.errors as Record<string, string | undefined>;

    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading={t('Webhooks')}
            subheading={t('Erhalte eine HTTP-Benachrichtigung, sobald sich ein Meetup oder ein Meetup-Termin ändert.')}
        >
            <div className="flex flex-col gap-3">
                <Text>
                    {t(
                        'Eine Webhook-Subscription sendet einen signierten HTTP-POST an deine URL, sobald sich eine der ausgewählten Ressourcen ändert. Neue Subscriptions müssen vom Vorstand des EINUNDZWANZIG e.V. freigeschaltet werden, bevor sie Zustellungen erhalten.',
                    )}
                </Text>
                {contactNpub ? (
                    <>
                        <Text>
                            {t(
                                'Eine feste Bearbeitungszeit nennen wir nicht — wir könnten sie nicht zusagen. Wenn du nichts hörst, frag per Nostr-DM nach:',
                            )}
                        </Text>
                        <CopyCode value={contactNpub} data-testid="webhook-contact-npub" />
                        <Link
                            href={`https://njump.me/${contactNpub}`}
                            external
                            variant="subtle"
                            className="self-start py-1 text-sm underline underline-offset-4"
                        >
                            {t('Profil auf njump öffnen')}
                        </Link>
                    </>
                ) : null}
            </div>

            {typeof plainTextSecret === 'string' && plainTextSecret !== dismissed ? (
                <Callout variant="success" data-testid="webhook-plain-text-secret">
                    <Callout.Heading>{t('Dein neues Webhook-Secret')}</Callout.Heading>
                    <Callout.Text>
                        {t(
                            'Kopiere das Secret jetzt. Ohne aktivierte Anzeige (siehe unten) wird es dir nur dieses eine Mal gezeigt.',
                        )}
                    </Callout.Text>
                    <CopyCode value={plainTextSecret} />
                    <Button
                        variant="ghost"
                        size="sm"
                        className="self-start"
                        onClick={() => setDismissed(plainTextSecret)}
                    >
                        {t('Verstanden')}
                    </Button>
                </Callout>
            ) : null}

            <form
                className="flex flex-col gap-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post(storeUrl, { preserveScroll: true, onSuccess: () => form.reset() });
                }}
            >
                <Input
                    name="url"
                    type="url"
                    label={t('Ziel-URL')}
                    placeholder="https://example.com/webhooks/einundzwanzig"
                    description={t('Muss https sein und öffentlich erreichbar (kein localhost, kein privates Netz).')}
                    value={form.data.url}
                    onValueChange={(value) => form.setData('url', String(value))}
                    error={errors.url}
                />
                <ResourceChoice
                    allowed={allowedResources}
                    value={form.data.resources}
                    onChange={(resources) => form.setData('resources', resources)}
                    error={errors.resources ?? errors['resources.0'] ?? errors['resources.1']}
                />
                <Switch
                    label={t('Secret dauerhaft abrufbar machen')}
                    description={t(
                        'Standardmäßig wird das Secret nur einmal direkt nach dem Erstellen angezeigt. Aktiviert, kannst du es jederzeit in der Liste unten wieder einsehen.',
                    )}
                    checked={form.data.reveal_secret}
                    onCheckedChange={(checked) => form.setData('reveal_secret', checked)}
                    data-testid="webhook-reveal-secret-field"
                />
                <Button
                    type="submit"
                    variant="primary"
                    icon={PlusIcon}
                    className="self-start"
                    loading={form.processing}
                >
                    {t('Webhook erstellen')}
                </Button>
            </form>

            <Heading level={3} size="lg">
                {t('Deine Webhooks')}
            </Heading>
            {subscriptions.length === 0 ? (
                <EmptyState>{t('Du hast noch keine Webhook-Subscription erstellt.')}</EmptyState>
            ) : (
                <ul className="flex flex-col gap-4">
                    {subscriptions.map((subscription) => (
                        <li key={subscription.id} className="rounded-lg border border-line p-4">
                            {editing === subscription.id ? (
                                <EditForm
                                    subscription={subscription}
                                    allowed={allowedResources}
                                    onClose={() => setEditing(null)}
                                />
                            ) : (
                                <SubscriptionRow
                                    subscription={subscription}
                                    onEdit={() => setEditing(subscription.id)}
                                />
                            )}
                        </li>
                    ))}
                </ul>
            )}
        </SettingsPage>
    );
}

function ResourceChoice({
    allowed,
    value,
    onChange,
    error,
}: {
    allowed: string[];
    value: string[];
    onChange: (resources: string[]) => void;
    error?: string;
}) {
    const { t } = useTranslator();
    return (
        <Checkbox.Group label={t('Ressourcen')} value={value} onValueChange={onChange} error={error}>
            {allowed.map((resource) => (
                <Checkbox key={resource} value={resource} label={resourceLabel(resource, t)} />
            ))}
        </Checkbox.Group>
    );
}

function SubscriptionRow({ subscription, onEdit }: { subscription: WebhookSubscriptionRow; onEdit: () => void }) {
    const { t } = useTranslator();
    const badge = statusBadge(t)[subscription.status];
    const options = { preserveScroll: true };

    return (
        <div className="flex flex-col gap-3">
            <div className="flex items-start justify-between gap-4">
                <div className="min-w-0">
                    <p className="truncate font-mono text-sm text-ink">{subscription.url}</p>
                    <p className="mt-1 text-xs text-ink-muted">
                        {subscription.resources.map((resource) => resourceLabel(resource, t)).join(', ')}
                    </p>
                </div>
                <StatusBadge
                    size="sm"
                    tone={badge.tone}
                    data-testid="webhook-status-badge"
                    data-status={subscription.status}
                >
                    {badge.label}
                </StatusBadge>
            </div>
            {subscription.secret !== null ? <CopyCode value={subscription.secret} /> : null}
            <div className="flex items-center gap-2">
                <Button variant="ghost" size="sm" icon={PencilIcon} onClick={onEdit}>
                    {t('Bearbeiten')}
                </Button>
                {subscription.status !== 'pending' ? (
                    <Button
                        variant="ghost"
                        size="sm"
                        icon={subscription.active ? PauseIcon : PlayIcon}
                        onClick={() => router.put(subscription.activityUrl, {}, options)}
                    >
                        {subscription.active ? t('Pausieren') : t('Fortsetzen')}
                    </Button>
                ) : null}
                <Tooltip content={t('Löschen')}>
                    <Button
                        variant="danger"
                        size="sm"
                        icon={TrashIcon}
                        aria-label={t('Webhook löschen')}
                        onClick={() => {
                            const question = t('Webhook wirklich löschen? Zustellungen an :url stoppen sofort.', {
                                url: subscription.url,
                            });
                            if (window.confirm(question)) router.delete(subscription.updateUrl, options);
                        }}
                    />
                </Tooltip>
            </div>
        </div>
    );
}

function EditForm({
    subscription,
    allowed,
    onClose,
}: {
    subscription: WebhookSubscriptionRow;
    allowed: string[];
    onClose: () => void;
}) {
    const { t } = useTranslator();
    const form = useForm({
        url: subscription.url,
        resources: subscription.resources,
        reveal_secret: subscription.revealSecret,
    });
    const errors = form.errors as Record<string, string | undefined>;

    return (
        <form
            className="flex flex-col gap-4"
            onSubmit={(event) => {
                event.preventDefault();
                form.put(subscription.updateUrl, { preserveScroll: true, onSuccess: onClose });
            }}
        >
            <Input
                name="url"
                type="url"
                label={t('Ziel-URL')}
                value={form.data.url}
                onValueChange={(value) => form.setData('url', String(value))}
                error={errors.url}
            />
            <ResourceChoice
                allowed={allowed}
                value={form.data.resources}
                onChange={(resources) => form.setData('resources', resources)}
                error={errors.resources ?? errors['resources.0'] ?? errors['resources.1']}
            />
            <Switch
                label={t('Secret dauerhaft abrufbar machen')}
                checked={form.data.reveal_secret}
                onCheckedChange={(checked) => form.setData('reveal_secret', checked)}
            />
            <div className="flex items-center gap-2">
                <Button type="submit" variant="primary" size="sm" loading={form.processing}>
                    {t('Speichern')}
                </Button>
                <Button type="button" variant="ghost" size="sm" onClick={onClose}>
                    {t('Abbrechen')}
                </Button>
            </div>
        </form>
    );
}

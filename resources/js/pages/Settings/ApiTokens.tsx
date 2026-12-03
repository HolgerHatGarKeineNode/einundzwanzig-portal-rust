import { Button, Callout, Field, Heading, Input, Text, Tooltip } from '@fluxui-dev/react';
import { TrashIcon } from '@fluxui-dev/react/icons';
import { router, useForm, usePage } from '@inertiajs/react';

import { CopyCode } from '@/components/portal/copy-code';
import { EmptyState } from '@/components/portal/empty-state';
import { SettingsPage } from '@/layouts/settings-page';
import { asDateTime, fromNow } from '@/lib/format';
import type { SettingsApiTokensProps } from '@/types/pages/settings';

/** `settings.api-tokens`: personal access tokens; a new token's plain text is shown exactly once. */
export default function ApiTokens({ seo, nav, tokens, storeUrl, now }: SettingsApiTokensProps) {
    const form = useForm({ name: '' });
    const { plainTextToken } = usePage().flash;

    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading="API Tokens"
            subheading="Erstelle persönliche Zugriffstokens, um über die API auf dein Konto zuzugreifen."
        >
            <Text>
                Mit einem persönlichen Zugriffstoken kannst du deine Kurse und Kurs-Events programmatisch über die API
                verwalten (z. B. zum Synchronisieren aus einem externen System). Sende das Token als Bearer-Token im
                Authorization-Header.
            </Text>
            <form
                className="flex flex-col gap-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post(storeUrl, { preserveScroll: true, onSuccess: () => form.reset() });
                }}
            >
                <Field>
                    <Field.Label>Token-Name</Field.Label>
                    <Field.Description>
                        Ein aussagekräftiger Name hilft dir, das Token später wiederzuerkennen.
                    </Field.Description>
                    <Input
                        name="name"
                        placeholder="z. B. Externer Kurs-Sync"
                        required
                        value={form.data.name}
                        onValueChange={(value) => form.setData('name', String(value))}
                        invalid={Boolean(form.errors.name)}
                    />
                    <Field.Error message={form.errors.name} />
                </Field>
                <Button type="submit" variant="primary" className="self-start" loading={form.processing}>
                    Token erstellen
                </Button>
            </form>
            {typeof plainTextToken === 'string' ? (
                <Callout variant="success" data-testid="api-token-plain-text">
                    <Callout.Heading>Dein neues API Token</Callout.Heading>
                    <Callout.Text>
                        Kopiere dein Token jetzt. Aus Sicherheitsgründen wird es dir nur dieses eine Mal angezeigt.
                    </Callout.Text>
                    <CopyCode value={plainTextToken} />
                </Callout>
            ) : null}
            <Heading level={3} size="lg">
                Aktive Tokens
            </Heading>
            {tokens.length === 0 ? (
                <EmptyState>Du hast noch keine API Tokens erstellt.</EmptyState>
            ) : (
                <ul className="flex flex-col divide-y divide-line">
                    {tokens.map((token) => (
                        <li key={token.id} className="flex items-center gap-3 py-3" data-testid="api-token">
                            <span className="flex min-w-0 flex-1 flex-col">
                                <span className="truncate font-medium text-ink">{token.name}</span>
                                <span className="text-sm text-ink-muted">
                                    {`Zuletzt verwendet: ${token.last_used_at !== null ? fromNow(token.last_used_at, now) : 'Nie'}`}
                                </span>
                                {token.created_at !== null ? (
                                    <span className="text-sm text-ink-muted">{`Erstellt: ${asDateTime(token.created_at)}`}</span>
                                ) : null}
                            </span>
                            <Tooltip content="Widerrufen">
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    icon={TrashIcon}
                                    aria-label="Token widerrufen"
                                    onClick={() => {
                                        const question = `Token „${token.name}“ wirklich widerrufen? Anwendungen, die es nutzen, verlieren den Zugriff.`;
                                        if (window.confirm(question))
                                            router.delete(token.destroy_url, { preserveScroll: true });
                                    }}
                                />
                            </Tooltip>
                        </li>
                    ))}
                </ul>
            )}
        </SettingsPage>
    );
}

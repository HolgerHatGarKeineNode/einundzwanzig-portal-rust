import { Avatar, Button, Checkbox, Heading, Link, Radio, Text } from '@fluxui-dev/react';
import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { StatusBadge } from '@/components/portal/status-badge';
import { Callout } from '@/components/portal/callout';
import { SettingsPage } from '@/layouts/settings-page';
import { asDateTime, limit } from '@/lib/format';
import { connectMill, dropFailedBunker, hasNostrExtension } from '@/lib/mill-auth';
import { type Translate, useTranslator } from '@/lib/translation';
import type {
    IdentityProof,
    MergeAccount,
    ProfileOption,
    ProfileSource,
    SettingsLinkIdentityProps,
} from '@/types/pages/settings';

const sourceLabels = (t: Translate): Record<ProfileSource, string> => ({
    survivor: t('Aktuell'),
    loser: t('Anderes Konto'),
    nostr: t('Nostr'),
});

/**
 * `settings.link-identity` (`livewire/settings/link-identity.blade.php`): a Lightning account signs a challenge
 * with its Nostr key; the server links the npub, or merges the account that already signs in with it.
 */
export default function LinkIdentity({
    seo,
    nav,
    mode,
    challenge,
    intent,
    proof,
    proofUrl,
    confirmUrl,
    dashboardUrl,
}: SettingsLinkIdentityProps) {
    const { t } = useTranslator();
    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading={t('Konten verbinden')}
            subheading={t(
                'Führe Lightning und Nostr zu einem Konto zusammen — alle deine Meetup-Leaderships bleiben erhalten.',
            )}
        >
            {mode === 'linked' ? (
                <Callout variant="success">
                    <Callout.Heading>{t('Alles verbunden')}</Callout.Heading>
                    <Callout.Text>
                        {t(
                            'Dein Konto ist bereits mit Lightning und Nostr verknüpft. Du kannst dich mit beiden anmelden — Lightning wird künftig abgelöst.',
                        )}
                    </Callout.Text>
                </Callout>
            ) : mode === 'lightning_hint' ? (
                <Callout variant="secondary">
                    <Callout.Heading>{t('Altes Lightning-Konto verbinden?')}</Callout.Heading>
                    <Callout.Text>
                        {t(
                            'Du bist mit Nostr angemeldet. Falls du ein älteres Lightning-Konto mit Meetups hast, melde dich einmalig per Lightning an und führe diesen Assistenten dann erneut aus — so verbindest du beide Konten sicher.',
                        )}
                    </Callout.Text>
                </Callout>
            ) : proof === null ? (
                <ProveStep
                    challenge={challenge ?? ''}
                    intent={intent}
                    proofUrl={proofUrl}
                    dashboardUrl={dashboardUrl}
                />
            ) : (
                <ConfirmStep proof={proof} proofUrl={proofUrl} confirmUrl={confirmUrl} dashboardUrl={dashboardUrl} />
            )}
        </SettingsPage>
    );
}

function ProveStep({
    challenge,
    intent,
    proofUrl,
    dashboardUrl,
}: {
    challenge: string;
    intent: string;
    proofUrl: string;
    dashboardUrl: string;
}) {
    const { t } = useTranslator();
    const { errors } = usePage().props;
    const [signing, setSigning] = useState(false);
    const [signerError, setSignerError] = useState<string | null>(null);
    // A failed signature is reported on `email`, as the old NostrLogin::verifyEvent did.
    const error = signerError ?? errors.nostr ?? errors.email;

    const signAndProve = async () => {
        if (signing) return;
        setSigning(true);
        setSignerError(null);
        const noSigner = t('Kein Nostr-Signierer gefunden. Bitte installiere eine Nostr-Browser-Extension.');
        try {
            // Without an extension, mill's NIP-46 bunker signs instead, as on the login page.
            if (!hasNostrExtension()) {
                try {
                    await connectMill(['nip46']);
                } catch {
                    dropFailedBunker();
                    throw new Error(noSigner);
                }
            }
            if (!window.nostr || typeof window.nostr.signEvent !== 'function') {
                dropFailedBunker();
                throw new Error(noSigner);
            }
            const signed = await window.nostr.signEvent({
                kind: 22242,
                created_at: Math.floor(Date.now() / 1000),
                tags: [['challenge', challenge]],
                content: intent,
            });
            // Extensions may return proxies; a JSON round-trip gives a plain, serialisable event.
            const event = JSON.parse(JSON.stringify(signed)) as Record<string, never>;
            router.post(proofUrl, { event }, { preserveScroll: true, onFinish: () => setSigning(false) });
        } catch (exception) {
            setSignerError(exception instanceof Error ? exception.message : 'Signatur fehlgeschlagen');
            setSigning(false);
        }
    };

    return (
        <div className="flex flex-col gap-6">
            <Callout variant="warning">
                <Callout.Heading>{t('Lightning-Login wird abgelöst')}</Callout.Heading>
                <Callout.Text>
                    {t(
                        'Verbinde jetzt dein Nostr-Konto mit diesem Konto. Deine Meetup-Leaderships und alles, was dir gehört, bleiben vollständig erhalten. Danach meldest du dich einfach mit Nostr an.',
                    )}
                </Callout.Text>
            </Callout>
            <div className="flex flex-col gap-2 text-sm text-ink-muted">
                <p>{t('So funktioniert es:')}</p>
                <ul className="list-disc space-y-1 ps-5">
                    <li>
                        {t(
                            'Du signierst eine einmalige Anfrage mit deinem Nostr-Schlüssel (Browser-Extension oder Amber).',
                        )}
                    </li>
                    <li>{t('Wir zeigen dir die erkannte npub — prüfe genau, dass es DEIN Schlüssel ist.')}</li>
                    <li>{t('Erst nach deiner Bestätigung werden die Konten zusammengeführt.')}</li>
                </ul>
            </div>
            {error ? (
                <Callout variant="danger" data-testid="link-identity-error">
                    <Callout.Text>{error}</Callout.Text>
                </Callout>
            ) : null}
            <Button variant="primary" className="w-full" loading={signing} onClick={signAndProve}>
                {signing ? t('Signiere…') : t('Mit Nostr signieren')}
            </Button>
            <Button variant="ghost" className="w-full" href={dashboardUrl}>
                {t('Später migrieren – zum Dashboard')}
            </Button>
        </div>
    );
}

function ConfirmStep({
    proof,
    proofUrl,
    confirmUrl,
    dashboardUrl,
}: {
    proof: IdentityProof;
    proofUrl: string;
    confirmUrl: string;
    dashboardUrl: string;
}) {
    const { t } = useTranslator();
    const form = useForm({ photo: proof.choices.photo, name: proof.choices.name, acknowledgedBackup: false });
    const { errors } = usePage().props;
    const profile = proof.nostrProfile;

    return (
        <form
            className="flex flex-col gap-6"
            onSubmit={(event) => {
                event.preventDefault();
                form.post(confirmUrl, { preserveScroll: true });
            }}
        >
            <Callout variant="secondary">
                <Callout.Heading>{t('Erkannte Nostr-Identität')}</Callout.Heading>
                <Callout.Text>
                    <code className="text-xs wrap-anywhere">{proof.npub}</code>
                </Callout.Text>
            </Callout>
            <Callout variant="warning">
                <Callout.Text>
                    {t(
                        'Stelle sicher, dass dies genau deine npub ist. Nach der Bestätigung meldest du dich mit diesem Schlüssel an.',
                    )}
                </Callout.Text>
            </Callout>

            <section className="flex flex-col gap-3 rounded-lg border border-line p-4">
                <Text className="font-semibold">{t('Nostr-Profil (live)')}</Text>
                {profile ? (
                    <div className="flex items-start gap-4">
                        {profile.picture ? <Avatar src={profile.picture} name={profile.name ?? ''} size="lg" /> : null}
                        <div className="flex min-w-0 flex-col gap-1 text-sm">
                            {profile.name ? <span className="font-medium text-ink">{profile.name}</span> : null}
                            {profile.nip05 ? <span className="text-ink-muted">{profile.nip05}</span> : null}
                            {profile.lud16 ? <span className="text-ink-muted">{profile.lud16}</span> : null}
                            {profile.website ? (
                                <span className="truncate text-ink-muted">{profile.website}</span>
                            ) : null}
                            {profile.about ? (
                                <p className="whitespace-pre-line text-ink-muted">{limit(profile.about, 280)}</p>
                            ) : null}
                        </div>
                    </div>
                ) : (
                    <Text className="text-sm">{t('Kein Nostr-Profil gefunden oder Relays nicht erreichbar.')}</Text>
                )}
            </section>

            {proof.willMerge ? (
                <>
                    <Callout variant="success">
                        <Callout.Heading>{t('Alle Leaderships bleiben erhalten')}</Callout.Heading>
                        <Callout.Text>
                            {t(
                                'Jede Meetup-Leadership und jeder Inhalt des anderen Kontos wird vollständig in dein aktuelles Konto übertragen. Erst danach wird das dann leere Konto gelöscht — du verlierst nichts.',
                            )}
                        </Callout.Text>
                    </Callout>
                    <Callout variant="warning">
                        <Callout.Heading>{t('Deine App meldet sich einmalig ab')}</Callout.Heading>
                        <Callout.Text>
                            {t(
                                'Bist du mit dieser npub in der Companion-App angemeldet, wird die App beim Verbinden abgemeldet. Melde dich dort danach einfach neu mit deinem Nostr-Schlüssel an — deine Meetups und Rechte sind unverändert.',
                            )}
                        </Callout.Text>
                    </Callout>
                </>
            ) : (
                <Callout variant="secondary">
                    <Callout.Text>
                        {t(
                            'Diese npub ist noch keinem Konto zugeordnet und wird einfach mit deinem aktuellen Konto verknüpft.',
                        )}
                    </Callout.Text>
                </Callout>
            )}

            <div className={proof.loser ? 'grid grid-cols-1 gap-4 md:grid-cols-2' : 'grid grid-cols-1 gap-4'}>
                <AccountCard title={t('Dein aktuelles Konto (bleibt)')} account={proof.survivor} absorbed={false} />
                {proof.loser ? (
                    <AccountCard title={t('Wird eingeschmolzen & gelöscht')} account={proof.loser} absorbed />
                ) : null}
            </div>

            <section className="flex flex-col gap-4 rounded-lg border border-line p-4">
                <Heading level={3} size="lg">
                    {t('Profil zusammenstellen')}
                </Heading>
                <Text className="text-sm">
                    {t(
                        'Wähle je Feld, welche Daten dein verbundenes Konto übernimmt. Nostr bringt oft ein Bild oder eine Lightning-Adresse mit, die du noch nicht hast.',
                    )}
                </Text>
                <ProfilePicker
                    label={t('Profilbild')}
                    photo
                    options={proof.photoOptions}
                    value={form.data.photo}
                    onChange={(value) => form.setData('photo', value)}
                />
                <ProfilePicker
                    label={t('Anzeigename')}
                    photo={false}
                    options={proof.nameOptions}
                    value={form.data.name}
                    onChange={(value) => form.setData('name', value)}
                />
            </section>

            <Callout variant="warning">
                <Callout.Heading>{t('Wichtig: Lightning wird deaktiviert')}</Callout.Heading>
                <Callout.Text>
                    {t(
                        'Nach dem Verbinden kannst du dich für dieses Konto NICHT mehr per Lightning anmelden. Dein Nostr-Schlüssel ist dann der einzige Zugang. Sichere dein Schlüssel-Backup (nsec bzw. Amber) besonders gut — verlierst du ihn, verlierst du den Zugang zum Konto.',
                    )}
                </Callout.Text>
            </Callout>
            <Checkbox
                label={t(
                    'Ich habe meinen Nostr-Schlüssel sicher gesichert und verstehe, dass der Lightning-Login danach deaktiviert ist.',
                )}
                checked={form.data.acknowledgedBackup}
                onCheckedChange={(checked) => form.setData('acknowledgedBackup', checked)}
                invalid={Boolean(form.errors.acknowledgedBackup)}
            />
            {form.errors.acknowledgedBackup ? (
                <Text className="text-sm text-danger">{form.errors.acknowledgedBackup}</Text>
            ) : null}
            {errors.nostr ? (
                <Callout variant="danger">
                    <Callout.Text>{errors.nostr}</Callout.Text>
                </Callout>
            ) : null}

            <div className="flex flex-wrap gap-3">
                <Button
                    type="submit"
                    variant="primary"
                    disabled={!form.data.acknowledgedBackup}
                    loading={form.processing}
                >
                    {t('Konten jetzt verbinden')}
                </Button>
                <Button type="button" variant="ghost" onClick={() => router.delete(proofUrl, { preserveScroll: true })}>
                    {t('Abbrechen')}
                </Button>
            </div>
            <Link href={dashboardUrl} className="self-center text-sm">
                {t('Später migrieren – zum Dashboard')}
            </Link>
        </form>
    );
}

function AccountCard({ title, account, absorbed }: { title: string; account: MergeAccount; absorbed: boolean }) {
    const { t } = useTranslator();
    const empty = account.leaderMeetups.length + account.memberMeetups.length + account.counts.length === 0;

    return (
        <section className="flex flex-col gap-3 rounded-lg border border-line p-4 text-sm" data-testid="merge-account">
            <StatusBadge size="sm" tone={absorbed ? 'warn' : 'success'} className="self-start">
                {title}
            </StatusBadge>
            <div className="flex items-center gap-3">
                <Avatar src={account.photo} name={account.name} />
                <div className="flex min-w-0 flex-col">
                    <span className="truncate font-medium text-ink">{account.name}</span>
                    <span className="text-xs text-ink-muted">
                        {`${t('Erstellt am')} ${account.createdAt ? asDateTime(account.createdAt) : '—'} · ${t('Reputation')} ${account.reputation}`}
                    </span>
                </div>
            </div>
            <div className="flex flex-wrap gap-1.5">
                <StatusBadge size="sm" tone={account.hasLightning ? 'accent' : 'neutral'}>
                    {account.hasLightning ? t('Lightning') : t('kein Lightning')}
                </StatusBadge>
                <StatusBadge size="sm" tone={account.hasNostr ? 'accent' : 'neutral'}>
                    {account.hasNostr ? t('Nostr') : t('kein Nostr')}
                </StatusBadge>
                {account.roles.map((role) => (
                    <StatusBadge key={role} size="sm" tone="warn">
                        {role}
                    </StatusBadge>
                ))}
            </div>
            {absorbed && !empty ? (
                <Text className="text-sm font-semibold">{t('Alles Folgende wird in dein Konto übertragen')}</Text>
            ) : null}
            <NameList title={t('Leiter von')} names={account.leaderMeetups} />
            <NameList title={t('Mitglied bei')} names={account.memberMeetups} />
            {account.counts.length > 0 ? (
                <div className="flex flex-col gap-1">
                    <span className="text-xs font-semibold text-ink-muted">{t('Erstellte Inhalte')}</span>
                    <dl className="grid grid-cols-2 gap-x-3 gap-y-0.5">
                        {account.counts.map(({ label, count }) => (
                            <div key={label} className="flex justify-between gap-2">
                                <dt className="truncate text-ink-muted">{label}</dt>
                                <dd className="font-medium text-ink">{count}</dd>
                            </div>
                        ))}
                    </dl>
                </div>
            ) : null}
            {empty ? <span className="text-xs text-ink-muted">{t('Keine weiteren Verknüpfungen.')}</span> : null}
        </section>
    );
}

function NameList({ title, names }: { title: string; names: string[] }) {
    if (names.length === 0) return null;

    return (
        <div className="flex flex-col gap-1">
            <span className="text-xs font-semibold text-ink-muted">{`${title} (${names.length})`}</span>
            <ul className="flex flex-col gap-0.5 text-ink">
                {names.map((name, index) => (
                    <li key={`${index}-${name}`}>{name}</li>
                ))}
            </ul>
        </div>
    );
}

function ProfilePicker({
    label,
    photo,
    options,
    value,
    onChange,
}: {
    label: string;
    photo: boolean;
    options: ProfileOption[];
    value: ProfileSource;
    onChange: (value: ProfileSource) => void;
}) {
    const { t } = useTranslator();
    return (
        <Radio.Group<ProfileSource> label={label} variant="cards" value={value} onValueChange={onChange}>
            {options.map((option) => (
                <Radio key={option.source} value={option.source}>
                    <span className="flex items-center gap-3">
                        {photo ? <Avatar src={option.preview} size="lg" /> : null}
                        <span className="flex flex-col">
                            <span className="text-xs text-ink-muted">
                                {option.isNew
                                    ? `${sourceLabels(t)[option.source]} · ${t('Neu')}`
                                    : sourceLabels(t)[option.source]}
                            </span>
                            {photo ? null : (
                                <span className="font-medium wrap-anywhere text-ink">{option.preview}</span>
                            )}
                        </span>
                    </span>
                </Radio>
            ))}
        </Radio.Group>
    );
}

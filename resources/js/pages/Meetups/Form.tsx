import { Button, Checkbox, Field, Heading, Input, Modal, Select, Switch, Text, Textarea } from '@fluxui-dev/react';
import { InformationCircleIcon, PlusIcon, StarIcon, UserMinusIcon, UserPlusIcon } from '@fluxui-dev/react/icons';
import { router, useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { PlateHeader } from '@/components/plate';
import { StatusBadge } from '@/components/portal/status-badge';
import { Callout } from '@/components/portal/callout';
import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, formGrid, FormPanel, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { NostrCalendarAddress } from '@/components/portal/nostr-calendar-address';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { FormLeader, MeetupFormProps, MeetupFormValues } from '@/types/pages/meetup-form';
import { requiredMark } from '@/components/portal/required-mark';

type SavedValues = MeetupFormValues & { logo: File | null; rateLimit?: never };

/**
 * `meetups.create` and `meetups.edit`: the meetup's details, links and switches, its logo, and on the edit page the
 * system information and the leaders. Cities can be added inline through the "Stadt hinzufügen" dialog.
 */
export default function MeetupForm({
    seo,
    meetup,
    form: initial,
    cities,
    countries,
    createdCityId,
    leaders,
    leaderStatus,
    urls,
}: MeetupFormProps) {
    const { t } = useTranslator();
    const { status } = useShared();
    const form = useForm<SavedValues>({ ...initial, logo: null });
    const { data, setData, errors, processing } = form;
    const [cityDialog, setCityDialog] = useState(false);

    useEffect(() => {
        if (createdCityId !== null) setData('city_id', String(createdCityId));
        // Only a newly created city changes the choice, not a re-render.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [createdCityId]);

    // Inertia sends a form with a file as multipart under any method, so the edit is a real PUT.
    const save = () => (meetup ? form.put(urls.submit, { preserveScroll: true }) : form.post(urls.submit));
    const text = (key: keyof MeetupFormValues) => (data[key] as string | null) ?? '';
    const setText = (key: keyof MeetupFormValues, value: string) => setData(key, value as never);
    const rateLimit = (errors as Record<string, string | undefined>).rateLimit;

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <PlateHeader
                    form
                    description={t('Name, Stadt und Kanäle deines Meetups.')}
                    domain="meetups"
                    title={meetup ? `${t('Meetup bearbeiten')}: ${meetup.name}` : t('Neues Meetup erstellen')}
                />

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        save();
                    }}
                >
                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Grundlegende Informationen')}</Legend>
                        <div className={formGrid}>
                            <div className="flex flex-col gap-3">
                                {meetup?.logo ? (
                                    <img
                                        src={meetup.logo}
                                        alt="Logo"
                                        className="size-20 rounded-xl border border-line object-cover"
                                    />
                                ) : null}
                                <FileUpload
                                    label={t('Logo')}
                                    accept="image/jpeg,image/png,image/webp,image/avif"
                                    text={t('JPEG, PNG, WebP or AVIF, at most 5 MB and 4000 × 4000 pixels')}
                                    onChange={(files) => setData('logo', files[0] ?? null)}
                                />
                                {errors.logo ? <Field.Error message={errors.logo} /> : null}
                            </div>
                            {/* ID, name and the map switch fill the column beside the tall logo drop zone. */}
                            <div className="flex flex-col gap-6">
                                {meetup ? (
                                    <Input
                                        label={t('ID')}
                                        descriptionTrailing={t('System-generierte ID (nur lesbar)')}
                                        value={String(meetup.id)}
                                        disabled
                                    />
                                ) : null}
                                <Input
                                    label={t('Name')}
                                    badge={requiredMark}
                                    required
                                    descriptionTrailing={t('Der Anzeigename für dieses Meetup')}
                                    value={data.name}
                                    onChange={(change) => setData('name', change.target.value)}
                                    error={errors.name}
                                />
                                <Switch
                                    align="start"
                                    label={t('Auf Karte sichtbar')}
                                    description={t('Soll dieses Meetup auf der Karte angezeigt werden?')}
                                    checked={data.visible_on_map}
                                    onCheckedChange={(checked) => setData('visible_on_map', checked)}
                                />
                            </div>
                            <div className="flex flex-col gap-2 lg:col-span-2">
                                <div className="flex flex-wrap items-end gap-2">
                                    <div className="min-w-0 flex-1 basis-64">
                                        <Combobox
                                            label={meetup ? t('Stadt') : `${t('Stadt')} *`}
                                            description={t('Die nächstgrößte Stadt oder Ort')}
                                            placeholder={t('Stadt auswählen')}
                                            value={data.city_id}
                                            onValueChange={(id) => setData('city_id', id)}
                                        >
                                            {cities.map((city) => (
                                                <Combobox.Option key={city.id} value={String(city.id)}>
                                                    {city.label}
                                                </Combobox.Option>
                                            ))}
                                        </Combobox>
                                    </div>
                                    {/* Beside the field it fills (OLD put it beside the label, above the select). */}
                                    <Button type="button" icon={PlusIcon} onClick={() => setCityDialog(true)}>
                                        {t('Stadt hinzufügen')}
                                    </Button>
                                </div>
                                {errors.city_id ? <Field.Error message={errors.city_id} /> : null}
                            </div>
                        </div>
                        <Textarea
                            label={t('Einführung')}
                            descriptionTrailing={t('Kurze Beschreibung des Meetups')}
                            rows={4}
                            value={text('intro')}
                            onChange={(change) => setText('intro', change.target.value)}
                            error={errors.intro}
                        />
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Links & Soziale Medien')}</Legend>
                        <div className={formGrid}>
                            <TextField
                                form={form}
                                name="webpage"
                                label={t('Webseite')}
                                type="url"
                                placeholder="https://example.com"
                                description={t('Offizielle Webseite oder Landingpage')}
                            />
                            <TextField
                                form={form}
                                name="telegram_link"
                                label={t('Telegram Link')}
                                type="url"
                                placeholder="https://t.me/gruppenname"
                                description={t('Link zur Telegram-Gruppe oder zum Kanal')}
                            />
                            <TextField
                                form={form}
                                name="twitter_username"
                                label={t('Twitter Benutzername')}
                                placeholder="benutzername"
                                description={t('Twitter-Handle ohne @ Symbol')}
                            />
                            <TextField
                                form={form}
                                name="matrix_group"
                                label={t('Matrix Gruppe')}
                                placeholder="#gruppe:matrix.org"
                                description={t('Matrix-Raum Bezeichner oder Link')}
                            />
                            <TextField
                                form={form}
                                name="nostr"
                                label={t('Nostr')}
                                placeholder="npub..."
                                description={t('Nostr öffentlicher Schlüssel oder Bezeichner')}
                            />
                            <TextField
                                form={form}
                                name="simplex"
                                label={t('SimpleX')}
                                description={t('SimpleX Chat Kontaktinformationen')}
                            />
                            <TextField
                                form={form}
                                name="signal"
                                label={t('Signal')}
                                description={t('Signal Kontakt- oder Gruppeninformationen')}
                            />
                        </div>
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Zusätzliche Informationen')}</Legend>
                        <div className={formGrid}>
                            <Select
                                label={t('Gemeinschaft')}
                                descriptionTrailing={t('Gemeinschafts- oder Organisationsname')}
                                value={text('community')}
                                onValueChange={(value) => setData('community', value || null)}
                                error={errors.community}
                            >
                                <option value="">{t('Keine')}</option>
                                <option value="einundzwanzig">{t('EINUNDZWANZIG Community')}</option>
                                <option value="bitcoin">{t('Allgemeine Bitcoin Community')}</option>
                            </Select>
                        </div>
                    </Fieldset>

                    {meetup ? (
                        <>
                            <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                                <Legend level={2}>{t('Anmeldung & Sichtbarkeit')}</Legend>
                                <div className="flex flex-col gap-5 rounded-xl border border-line p-4">
                                    <Switch
                                        label={t('Anmeldung (RSVP) aktivieren')}
                                        description={t(
                                            'Besucher können sich für Termine an- oder abmelden („Ich komme“ / „Vielleicht“).',
                                        )}
                                        checked={data.rsvp_enabled}
                                        onCheckedChange={(checked) => setData('rsvp_enabled', checked)}
                                    />
                                    <div data-testid="attendees-public-block">
                                        <Switch
                                            label={t('Teilnehmerliste öffentlich zeigen')}
                                            description={t(
                                                'Aus: Zu-/Absagen und Zähler bleiben öffentlich verborgen. Du und weitere Leader seht sie weiterhin.',
                                            )}
                                            checked={data.attendees_public}
                                            disabled={!data.rsvp_enabled}
                                            onCheckedChange={(checked) => setData('attendees_public', checked)}
                                        />
                                        {data.rsvp_enabled ? null : (
                                            <p
                                                className="mt-2 text-sm text-ink-muted"
                                                data-testid="attendees-public-hint"
                                            >
                                                {t(
                                                    'Schalte zuerst die Anmeldung ein — ohne sie gibt es keine Teilnehmerliste, die sich zeigen ließe.',
                                                )}
                                            </p>
                                        )}
                                    </div>
                                </div>
                            </Fieldset>

                            <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                                <Legend level={2}>{t('Nostr-Veröffentlichung')}</Legend>
                                <div className="flex flex-col gap-4 rounded-xl border border-line p-4">
                                    <Switch
                                        label={t('Meetup und Termine auf Nostr veröffentlichen')}
                                        description={t(
                                            'Aus: Es werden keine Nostr-Kalender-Events für dieses Meetup gesendet. An: Meetup und kommende Termine werden nach und nach als NIP-52-Kalender-Events an die konfigurierten Relays veröffentlicht — meist innerhalb weniger Minuten, öffentlich und für jeden Nostr-Client sichtbar.',
                                        )}
                                        checked={data.nostr_publishing_enabled}
                                        onCheckedChange={(checked) => setData('nostr_publishing_enabled', checked)}
                                    />
                                    {meetup.nostrAddress?.state === 'published' || data.nostr_publishing_enabled ? (
                                        <NostrCalendarAddress address={meetup.nostrAddress} />
                                    ) : null}
                                </div>
                            </Fieldset>

                            <FormPanel title={t('Systeminformationen')}>
                                <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                                    <Input
                                        label={t('Erstellt von')}
                                        descriptionTrailing={t('Ersteller des Meetups')}
                                        value={meetup.creatorName ?? t('Unbekannt')}
                                        disabled
                                    />
                                    <Input
                                        label={t('Erstellt am')}
                                        descriptionTrailing={t('Wann dieses Meetup erstellt wurde')}
                                        value={meetup.createdAt ? asDateTime(meetup.createdAt) : ''}
                                        disabled
                                    />
                                    <Input
                                        label={t('Aktualisiert am')}
                                        descriptionTrailing={t('Letzte Änderungszeit')}
                                        value={meetup.updatedAt ? asDateTime(meetup.updatedAt) : ''}
                                        disabled
                                    />
                                </div>
                            </FormPanel>
                        </>
                    ) : null}

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button variant="ghost" type="button" onClick={() => history.back()}>
                            {t('Abbrechen')}
                        </Button>
                        <div className="flex flex-wrap items-center gap-4">
                            {status ? <Text className="font-medium text-success">{status}</Text> : null}
                            {rateLimit ? <Text className="font-medium text-danger">{rateLimit}</Text> : null}
                            {processing ? <Text className="text-sm">{t('Wird gespeichert…')}</Text> : null}
                            <Button variant="primary" type="submit">
                                {meetup ? t('Meetup aktualisieren') : t('Meetup erstellen')}
                            </Button>
                        </div>
                    </div>
                </form>

                {meetup && leaders && urls.leaders ? (
                    <Leaders leaders={leaders} status={leaderStatus} url={urls.leaders} />
                ) : null}

                <CityDialog open={cityDialog} onOpenChange={setCityDialog} countries={countries} url={urls.cities} />
            </div>
        </PublicPage>
    );
}

type TextFieldProps = {
    form: ReturnType<typeof useForm<SavedValues>>;
    name: keyof MeetupFormValues;
    label: string;
    description: string;
    type?: 'text' | 'url';
    placeholder?: string;
};

function TextField({ form, name, label, description, type = 'text', placeholder }: TextFieldProps) {
    return (
        <Input
            type={type}
            label={label}
            descriptionTrailing={description}
            placeholder={placeholder}
            value={(form.data[name] as string | null) ?? ''}
            onChange={(change) => form.setData(name, change.target.value as never)}
            error={form.errors[name]}
        />
    );
}

/** "Leader verwalten": appoint by npub, revoke anyone but the creator. */
function Leaders({ leaders, status, url }: { leaders: FormLeader[]; status: string | null; url: string }) {
    const { t } = useTranslator();
    const form = useForm({ leaderNpub: '' });

    return (
        <Fieldset panel className="flex flex-col gap-6">
            <Legend level={2}>{t('Leader verwalten')}</Legend>
            <Callout icon={InformationCircleIcon} variant="secondary" heading={t('Was ist ein Leader?')}>
                <Callout.Text>
                    {t(
                        'Leader dürfen dieses Meetup bearbeiten und selbst weitere Leader einsetzen. Setze nur Personen ein, denen du vertraust.',
                    )}
                </Callout.Text>
                <Callout.Text>
                    {t(
                        'Frag die Person nach ihrem Nostr-Schlüssel (npub). Sie findet ihn in ihrer Nostr-App oder in ihrem Portal-Profil — er beginnt mit „npub1…“.',
                    )}
                </Callout.Text>
            </Callout>
            <form
                className="flex flex-col gap-3 sm:flex-row sm:items-end"
                onSubmit={(submit) => {
                    submit.preventDefault();
                    form.post(url, {
                        preserveScroll: true,
                        onSuccess: () => form.reset(),
                    });
                }}
            >
                <div className="flex-1">
                    <Input
                        label={t('npub der Person')}
                        placeholder="npub1…"
                        value={form.data.leaderNpub}
                        onChange={(change) => form.setData('leaderNpub', change.target.value)}
                        error={form.errors.leaderNpub}
                    />
                </div>
                <Button type="submit" variant="primary" icon={UserPlusIcon} disabled={form.processing}>
                    {t('Als Leader einsetzen')}
                </Button>
            </form>
            {status ? <Text className="font-medium text-success">{status}</Text> : null}
            <div className="flex flex-col gap-2">
                <Text className="font-medium">{t('Aktuelle Leader')}</Text>
                {leaders.map((leader) => (
                    <div key={leader.id} className="flex items-center gap-3 rounded-xl border border-line p-3">
                        <EntityAvatar src={leader.avatar} domain="identity" className="size-8 rounded-full" />
                        <div className="flex min-w-0 flex-1 flex-col">
                            <span className="truncate font-semibold">{leader.name}</span>
                            {leader.nostr ? (
                                <span className="truncate font-mono text-xs text-ink-muted">{leader.nostr}</span>
                            ) : null}
                        </div>
                        {leader.isCreator ? (
                            <StatusBadge tone="accent" icon={StarIcon}>
                                {t('Ersteller')}
                            </StatusBadge>
                        ) : (
                            <Button
                                type="button"
                                size="sm"
                                variant="ghost"
                                icon={UserMinusIcon}
                                onClick={() => {
                                    if (
                                        confirm(
                                            t(
                                                ':name die Leader-Rolle entziehen? Die Person bleibt Mitglied, kann das Meetup aber nicht mehr bearbeiten.',
                                                { name: leader.name },
                                            ),
                                        )
                                    )
                                        router.delete(`${url}/${leader.id}`, {
                                            preserveScroll: true,
                                        });
                                }}
                            >
                                {t('Entziehen')}
                            </Button>
                        )}
                    </div>
                ))}
            </div>
        </Fieldset>
    );
}

type CityDialogProps = {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    countries: MeetupFormProps['countries'];
    url: string;
};

/** "Stadt hinzufügen": a city by name, country and coordinates; a same-named one needs a confirmation. */
function CityDialog({ open, onOpenChange, countries, url }: CityDialogProps) {
    const { t } = useTranslator();
    const form = useForm({
        newCityName: '',
        newCityCountryId: null as string | null,
        newCityLatitude: '',
        newCityLongitude: '',
        confirmDuplicateCity: false,
    });
    const { data, setData, errors, processing } = form;

    return (
        <Modal name="add-city" flyout open={open} onOpenChange={onOpenChange}>
            <form
                className="flex flex-col gap-6"
                onSubmit={(submit) => {
                    submit.preventDefault();
                    form.post(url, {
                        preserveScroll: true,
                        preserveState: true,
                        onSuccess: () => {
                            form.reset();
                            onOpenChange(false);
                        },
                    });
                }}
            >
                <div>
                    <Heading size="lg">{t('Stadt hinzufügen')}</Heading>
                    <Text className="mt-2">{t('Füge eine neue Stadt zur Datenbank hinzu.')}</Text>
                </div>
                <div className="flex flex-col gap-3">
                    <Input
                        label={t('Stadtname')}
                        badge={requiredMark}
                        required
                        placeholder={t('z.B. Berlin')}
                        value={data.newCityName}
                        onChange={(change) => setData('newCityName', change.target.value)}
                        error={errors.newCityName}
                    />
                    {errors.newCityName || data.confirmDuplicateCity ? (
                        <Checkbox
                            label={t('Trotzdem als weiteren Ort gleichen Namens anlegen')}
                            checked={data.confirmDuplicateCity}
                            onCheckedChange={(checked) => setData('confirmDuplicateCity', checked === true)}
                        />
                    ) : null}
                </div>
                <div className="flex flex-col gap-2">
                    <Combobox
                        label={`${t('Land')} *`}
                        placeholder={t('Land auswählen')}
                        value={data.newCityCountryId}
                        onValueChange={(id) => setData('newCityCountryId', id)}
                    >
                        {countries.map((country) => (
                            <Combobox.Option key={country.id} value={String(country.id)}>
                                {country.name}
                            </Combobox.Option>
                        ))}
                    </Combobox>
                    {errors.newCityCountryId ? <Field.Error message={errors.newCityCountryId} /> : null}
                </div>
                <div className="grid grid-cols-2 gap-4">
                    <Input
                        type="number"
                        step="0.000001"
                        label={t('Breitengrad')}
                        badge={requiredMark}
                        required
                        placeholder="52.520008"
                        value={data.newCityLatitude}
                        onChange={(change) => setData('newCityLatitude', change.target.value)}
                        error={errors.newCityLatitude}
                    />
                    <Input
                        type="number"
                        step="0.000001"
                        label={t('Längengrad')}
                        badge={requiredMark}
                        required
                        placeholder="13.404954"
                        value={data.newCityLongitude}
                        onChange={(change) => setData('newCityLongitude', change.target.value)}
                        error={errors.newCityLongitude}
                    />
                </div>
                <div className="flex justify-end gap-2">
                    <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
                        {t('Abbrechen')}
                    </Button>
                    <Button type="submit" variant="primary" disabled={processing}>
                        {t('Stadt erstellen')}
                    </Button>
                </div>
            </form>
        </Modal>
    );
}

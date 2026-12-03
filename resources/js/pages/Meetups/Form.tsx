import {
    Badge,
    Button,
    Callout,
    Checkbox,
    Field,
    Heading,
    Input,
    Modal,
    Select,
    Switch,
    Text,
    Textarea,
} from '@fluxui-dev/react';
import { InformationCircleIcon, PlusIcon, StarIcon, UserMinusIcon, UserPlusIcon } from '@fluxui-dev/react/icons';
import { router, useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { NostrCalendarAddress } from '@/components/portal/nostr-calendar-address';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import type { FormLeader, MeetupFormProps, MeetupFormValues } from '@/types/pages/meetup-form';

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
                <Heading level={1} size="xl">
                    {meetup ? `Meetup bearbeiten: ${meetup.name}` : 'Neues Meetup erstellen'}
                </Heading>

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        save();
                    }}
                >
                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Grundlegende Informationen</Legend>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            <div className="flex flex-col gap-3">
                                {meetup?.logo ? (
                                    <img
                                        src={meetup.logo}
                                        alt="Logo"
                                        className="size-20 rounded-xl border border-line object-cover"
                                    />
                                ) : null}
                                <FileUpload
                                    label="Logo"
                                    accept="image/jpeg,image/png,image/webp,image/avif"
                                    text="JPEG, PNG, WebP oder AVIF, höchstens 5 MB und 4000 × 4000 Pixel"
                                    onChange={(files) => setData('logo', files[0] ?? null)}
                                />
                                {errors.logo ? <Field.Error message={errors.logo} /> : null}
                            </div>
                            {meetup ? (
                                <Input
                                    label="ID"
                                    descriptionTrailing="System-generierte ID (nur lesbar)"
                                    value={String(meetup.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label="Name"
                                badge="*"
                                required
                                descriptionTrailing="Der Anzeigename für dieses Meetup"
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            <div className="flex flex-col gap-2">
                                <div className="flex items-center justify-end">
                                    <Button
                                        type="button"
                                        size="xs"
                                        variant="ghost"
                                        icon={PlusIcon}
                                        onClick={() => setCityDialog(true)}
                                    >
                                        Stadt hinzufügen
                                    </Button>
                                </div>
                                <Combobox
                                    label={meetup ? 'Stadt' : 'Stadt *'}
                                    description="Die nächstgrößte Stadt oder Ort"
                                    placeholder="Stadt auswählen"
                                    value={data.city_id}
                                    onValueChange={(id) => setData('city_id', id)}
                                >
                                    {cities.map((city) => (
                                        <Combobox.Option key={city.id} value={String(city.id)}>
                                            {city.label}
                                        </Combobox.Option>
                                    ))}
                                </Combobox>
                                {errors.city_id ? <Field.Error message={errors.city_id} /> : null}
                            </div>
                            <Switch
                                label="Auf Karte sichtbar"
                                description="Soll dieses Meetup auf der Karte angezeigt werden?"
                                checked={data.visible_on_map}
                                onCheckedChange={(checked) => setData('visible_on_map', checked)}
                            />
                        </div>
                        <Textarea
                            label="Einführung"
                            descriptionTrailing="Kurze Beschreibung des Meetups"
                            rows={4}
                            value={text('intro')}
                            onChange={(change) => setText('intro', change.target.value)}
                            error={errors.intro}
                        />
                    </Fieldset>

                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Links & Soziale Medien</Legend>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            <TextField
                                form={form}
                                name="webpage"
                                label="Webseite"
                                type="url"
                                placeholder="https://example.com"
                                description="Offizielle Webseite oder Landingpage"
                            />
                            <TextField
                                form={form}
                                name="telegram_link"
                                label="Telegram Link"
                                type="url"
                                placeholder="https://t.me/gruppenname"
                                description="Link zur Telegram-Gruppe oder zum Kanal"
                            />
                            <TextField
                                form={form}
                                name="twitter_username"
                                label="Twitter Benutzername"
                                placeholder="benutzername"
                                description="Twitter-Handle ohne @ Symbol"
                            />
                            <TextField
                                form={form}
                                name="matrix_group"
                                label="Matrix Gruppe"
                                placeholder="#gruppe:matrix.org"
                                description="Matrix-Raum Bezeichner oder Link"
                            />
                            <TextField
                                form={form}
                                name="nostr"
                                label="Nostr"
                                placeholder="npub..."
                                description="Nostr öffentlicher Schlüssel oder Bezeichner"
                            />
                        </div>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            <TextField
                                form={form}
                                name="simplex"
                                label="SimpleX"
                                description="SimpleX Chat Kontaktinformationen"
                            />
                            <TextField
                                form={form}
                                name="signal"
                                label="Signal"
                                description="Signal Kontakt- oder Gruppeninformationen"
                            />
                        </div>
                    </Fieldset>

                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Zusätzliche Informationen</Legend>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            <Select
                                label="Gemeinschaft"
                                descriptionTrailing="Gemeinschafts- oder Organisationsname"
                                value={text('community')}
                                onValueChange={(value) => setData('community', value || null)}
                                error={errors.community}
                            >
                                <option value="">Keine</option>
                                <option value="einundzwanzig">EINUNDZWANZIG Community</option>
                                <option value="bitcoin">Allgemeine Bitcoin Community</option>
                            </Select>
                        </div>
                    </Fieldset>

                    {meetup ? (
                        <>
                            <Fieldset disabled={processing} className="flex flex-col gap-6">
                                <Legend>Anmeldung & Sichtbarkeit</Legend>
                                <div className="flex flex-col gap-5 rounded-xl border border-line p-4">
                                    <Switch
                                        label="Anmeldung (RSVP) aktivieren"
                                        description="Besucher können sich für Termine an- oder abmelden („Ich komme“ / „Vielleicht“)."
                                        checked={data.rsvp_enabled}
                                        onCheckedChange={(checked) => setData('rsvp_enabled', checked)}
                                    />
                                    <div data-testid="attendees-public-block">
                                        <Switch
                                            label="Teilnehmerliste öffentlich zeigen"
                                            description="Aus: Zu-/Absagen und Zähler bleiben öffentlich verborgen. Du und weitere Leader seht sie weiterhin."
                                            checked={data.attendees_public}
                                            disabled={!data.rsvp_enabled}
                                            onCheckedChange={(checked) => setData('attendees_public', checked)}
                                        />
                                        {data.rsvp_enabled ? null : (
                                            <p
                                                className="mt-2 text-sm text-ink-muted"
                                                data-testid="attendees-public-hint"
                                            >
                                                Schalte zuerst die Anmeldung ein — ohne sie gibt es keine
                                                Teilnehmerliste, die sich zeigen ließe.
                                            </p>
                                        )}
                                    </div>
                                </div>
                            </Fieldset>

                            <Fieldset disabled={processing} className="flex flex-col gap-6">
                                <Legend>Nostr-Veröffentlichung</Legend>
                                <div className="flex flex-col gap-4 rounded-xl border border-line p-4">
                                    <Switch
                                        label="Meetup und Termine auf Nostr veröffentlichen"
                                        description="Aus: Es werden keine Nostr-Kalender-Events für dieses Meetup gesendet. An: Meetup und kommende Termine werden nach und nach als NIP-52-Kalender-Events an die konfigurierten Relays veröffentlicht — meist innerhalb weniger Minuten, öffentlich und für jeden Nostr-Client sichtbar."
                                        checked={data.nostr_publishing_enabled}
                                        onCheckedChange={(checked) => setData('nostr_publishing_enabled', checked)}
                                    />
                                    {meetup.nostrAddress?.state === 'published' || data.nostr_publishing_enabled ? (
                                        <NostrCalendarAddress address={meetup.nostrAddress} />
                                    ) : null}
                                </div>
                            </Fieldset>

                            <Fieldset className="flex flex-col gap-6">
                                <Legend>Systeminformationen</Legend>
                                <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                                    <Input
                                        label="Erstellt von"
                                        descriptionTrailing="Ersteller des Meetups"
                                        value={meetup.creatorName ?? 'Unbekannt'}
                                        disabled
                                    />
                                    <Input
                                        label="Erstellt am"
                                        descriptionTrailing="Wann dieses Meetup erstellt wurde"
                                        value={meetup.createdAt ? asDateTime(meetup.createdAt) : ''}
                                        disabled
                                    />
                                    <Input
                                        label="Aktualisiert am"
                                        descriptionTrailing="Letzte Änderungszeit"
                                        value={meetup.updatedAt ? asDateTime(meetup.updatedAt) : ''}
                                        disabled
                                    />
                                </div>
                            </Fieldset>
                        </>
                    ) : null}

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button variant="ghost" type="button" onClick={() => history.back()}>
                            Abbrechen
                        </Button>
                        <div className="flex flex-wrap items-center gap-4">
                            {status ? <Text className="font-medium text-success-content">{status}</Text> : null}
                            {rateLimit ? <Text className="font-medium text-danger-content">{rateLimit}</Text> : null}
                            {processing ? <Text className="text-sm">Wird gespeichert…</Text> : null}
                            <Button variant="primary" type="submit">
                                {meetup ? 'Meetup aktualisieren' : 'Meetup erstellen'}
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
    const form = useForm({ leaderNpub: '' });

    return (
        <Fieldset className="mt-2 flex flex-col gap-6 border-t border-line pt-10">
            <Legend>Leader verwalten</Legend>
            <Callout icon={InformationCircleIcon} color="amber" heading="Was ist ein Leader?">
                <Callout.Text>
                    Leader dürfen dieses Meetup bearbeiten und selbst weitere Leader einsetzen. Setze nur Personen ein,
                    denen du vertraust.
                </Callout.Text>
                <Callout.Text>
                    Frag die Person nach ihrem Nostr-Schlüssel (npub). Sie findet ihn in ihrer Nostr-App oder in ihrem
                    Portal-Profil — er beginnt mit „npub1…“.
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
                        label="npub der Person"
                        placeholder="npub1…"
                        value={form.data.leaderNpub}
                        onChange={(change) => form.setData('leaderNpub', change.target.value)}
                        error={form.errors.leaderNpub}
                    />
                </div>
                <Button type="submit" variant="primary" icon={UserPlusIcon} disabled={form.processing}>
                    Als Leader einsetzen
                </Button>
            </form>
            {status ? <Text className="font-medium text-success-content">{status}</Text> : null}
            <div className="flex flex-col gap-2">
                <Text className="font-medium">Aktuelle Leader</Text>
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
                            <Badge color="amber" icon={StarIcon}>
                                Ersteller
                            </Badge>
                        ) : (
                            <Button
                                type="button"
                                size="sm"
                                variant="ghost"
                                icon={UserMinusIcon}
                                onClick={() => {
                                    if (
                                        confirm(
                                            `${leader.name} die Leader-Rolle entziehen? Die Person bleibt Mitglied, kann das Meetup aber nicht mehr bearbeiten.`,
                                        )
                                    )
                                        router.delete(`${url}/${leader.id}`, {
                                            preserveScroll: true,
                                        });
                                }}
                            >
                                Entziehen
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
                    <Heading size="lg">Stadt hinzufügen</Heading>
                    <Text className="mt-2">Füge eine neue Stadt zur Datenbank hinzu.</Text>
                </div>
                <div className="flex flex-col gap-3">
                    <Input
                        label="Stadtname"
                        badge="*"
                        required
                        placeholder="z.B. Berlin"
                        value={data.newCityName}
                        onChange={(change) => setData('newCityName', change.target.value)}
                        error={errors.newCityName}
                    />
                    {errors.newCityName || data.confirmDuplicateCity ? (
                        <Checkbox
                            label="Trotzdem als weiteren Ort gleichen Namens anlegen"
                            checked={data.confirmDuplicateCity}
                            onCheckedChange={(checked) => setData('confirmDuplicateCity', checked === true)}
                        />
                    ) : null}
                </div>
                <div className="flex flex-col gap-2">
                    <Combobox
                        label="Land *"
                        placeholder="Land auswählen"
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
                        label="Breitengrad"
                        badge="*"
                        required
                        placeholder="52.520008"
                        value={data.newCityLatitude}
                        onChange={(change) => setData('newCityLatitude', change.target.value)}
                        error={errors.newCityLatitude}
                    />
                    <Input
                        type="number"
                        step="0.000001"
                        label="Längengrad"
                        badge="*"
                        required
                        placeholder="13.404954"
                        value={data.newCityLongitude}
                        onChange={(change) => setData('newCityLongitude', change.target.value)}
                        error={errors.newCityLongitude}
                    />
                </div>
                <div className="flex justify-end gap-2">
                    <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
                        Abbrechen
                    </Button>
                    <Button type="submit" variant="primary" disabled={processing}>
                        Stadt erstellen
                    </Button>
                </div>
            </form>
        </Modal>
    );
}

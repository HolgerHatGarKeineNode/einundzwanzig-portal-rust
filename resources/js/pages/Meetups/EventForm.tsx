import { Badge, Button, Card, Field, Heading, Input, Modal, Select, Switch, Text, Textarea } from '@fluxui-dev/react';
import { ArrowPathIcon, MapPinIcon, PlusIcon, TrashIcon } from '@fluxui-dev/react/icons';
import { Link, router, useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { PlateHeader } from '@/components/plate';
import { StatusBadge } from '@/components/portal/status-badge';
import { Callout } from '@/components/portal/callout';
import { Fieldset, formGrid, Legend } from '@/components/flux-gaps/fieldset';
import { OsmPlacePicker } from '@/components/portal/osm-place-picker';
import { TagPicker } from '@/components/portal/tag-picker';
import { PublicPage } from '@/layouts/public-page';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { EventFormValues, MeetupEventFormProps } from '@/types/pages/meetup-event-form';
import { requiredMark } from '@/components/portal/required-mark';

/**
 * `meetups.create-edit-events`: one date of a meetup, or in create mode a whole series of them. A series cannot be
 * changed once it exists; saving an occurrence changes that one date only.
 */
export default function MeetupEventForm({
    seo,
    meetup,
    event,
    form: initial,
    timezone,
    tags,
    tagPicker,
    tagsRequired,
    osmCountry,
    needsOsmHint,
    maxLinks,
    recurrenceTypes,
    daysOfWeek,
    dayPositions,
    previewDates = [],
    urls,
}: MeetupEventFormProps) {
    const { t, tChoice } = useTranslator();
    const { status } = useShared();
    const form = useForm<EventFormValues>(initial);
    const { data, setData, errors, processing } = form;
    const series = data.seriesMode && !event;

    useEffect(() => {
        if (!series) return;
        router.reload({
            only: ['previewDates'],
            data: {
                startDate: data.startDate,
                startTime: data.startTime,
                endDate: data.endDate,
                recurrenceType: data.recurrenceType,
                recurrenceDayOfWeek: data.recurrenceDayOfWeek,
                recurrenceDayPosition: data.recurrenceDayPosition,
            },
        });
    }, [
        series,
        data.startDate,
        data.startTime,
        data.endDate,
        data.recurrenceType,
        data.recurrenceDayOfWeek,
        data.recurrenceDayPosition,
    ]);

    const save = () => (event ? form.put(urls.submit) : form.post(urls.submit));
    const setLink = (index: number, key: 'url' | 'label', value: string) =>
        setData(
            'links',
            data.links.map((link, at) => (at === index ? { ...link, [key]: value } : link)),
        );

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <PlateHeader
                    form
                    description={t('Wann und wo sich das Meetup trifft.')}
                    domain="meetupEvents"
                    title={`${event ? t('Event bearbeiten') : t('Neues Event erstellen')}: ${meetup.name}`}
                />

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        if (!series) save();
                    }}
                >
                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Event Details')}</Legend>

                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                            <Input
                                type="date"
                                required
                                label={series ? t('Startdatum') : t('Datum')}
                                badge={requiredMark}
                                descriptionTrailing={
                                    series ? t('Datum des ersten Termins') : t('An welchem Tag findet das Event statt?')
                                }
                                value={data.startDate}
                                onChange={(change) => setData('startDate', change.target.value)}
                                error={errors.startDate}
                            />
                            <Input
                                type="time"
                                required
                                label={t('Startzeit')}
                                badge={requiredMark}
                                descriptionTrailing={`${t('Um wie viel Uhr startet das Event?')} (${timezone})`}
                                value={data.startTime}
                                onChange={(change) => setData('startTime', change.target.value)}
                                error={errors.startTime}
                            />
                            <Input
                                type="time"
                                label={t('Endzeit')}
                                descriptionTrailing={t(
                                    'Optional. Eine Zeit vor dem Beginn bedeutet: das Event endet nach Mitternacht.',
                                )}
                                value={data.endTime ?? ''}
                                onChange={(change) => setData('endTime', change.target.value || null)}
                                error={errors.endTime}
                            />
                        </div>

                        {event?.in_series ? (
                            <Callout
                                icon={ArrowPathIcon}
                                variant="secondary"
                                heading={t('Dieses Event gehört zu einer Serie')}
                            >
                                <Callout.Text>
                                    {t(
                                        'Die Serieneinstellungen lassen sich nach dem Anlegen nicht mehr ändern. Was du hier speicherst, gilt nur für diesen einen Termin — die übrigen Termine der Serie bleiben unverändert.',
                                    )}
                                </Callout.Text>
                            </Callout>
                        ) : null}
                        {event && !event.in_series ? (
                            <Text className="flex items-start gap-2 text-sm">
                                <ArrowPathIcon className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                                <span>
                                    {t('Serientermine bestimmst du beim Erstellen. Später geht das nicht mehr.')}
                                </span>
                            </Text>
                        ) : null}

                        {!event ? (
                            <Switch
                                label={t('Serientermine erstellen')}
                                description={t(
                                    'Aktiviere diese Option, um mehrere Events mit regelmäßigen Abständen zu erstellen',
                                )}
                                checked={data.seriesMode}
                                onCheckedChange={(checked) => setData('seriesMode', checked)}
                            />
                        ) : null}

                        {series ? (
                            <>
                                <div className={formGrid}>
                                    <Input
                                        type="date"
                                        required
                                        label={t('Enddatum')}
                                        badge={requiredMark}
                                        descriptionTrailing={t('Datum des letzten Termins')}
                                        value={data.endDate ?? ''}
                                        onChange={(change) => setData('endDate', change.target.value || null)}
                                        error={errors.endDate}
                                    />
                                    <Select
                                        required
                                        label={t('Wiederholungstyp')}
                                        badge={requiredMark}
                                        descriptionTrailing={t('Wie oft soll das Event wiederholt werden?')}
                                        value={data.recurrenceType ?? ''}
                                        onValueChange={(value) =>
                                            setData(
                                                'recurrenceType',
                                                (value || null) as EventFormValues['recurrenceType'],
                                            )
                                        }
                                        error={errors.recurrenceType}
                                    >
                                        {recurrenceTypes.map((type) => (
                                            <option key={type.value} value={type.value}>
                                                {type.label}
                                            </option>
                                        ))}
                                    </Select>
                                </div>
                                <div className={formGrid}>
                                    <Select
                                        label={t('Wochentag')}
                                        descriptionTrailing={t('An welchem Wochentag soll das Event stattfinden?')}
                                        value={data.recurrenceDayOfWeek ?? ''}
                                        onValueChange={(value) => setData('recurrenceDayOfWeek', value || null)}
                                    >
                                        <option value="">{t('Automatisch (wie Startdatum)')}</option>
                                        {daysOfWeek.map((day) => (
                                            <option key={day.value} value={day.value}>
                                                {day.label}
                                            </option>
                                        ))}
                                    </Select>
                                    <Select
                                        label={t('Position im Monat')}
                                        descriptionTrailing={t('Welcher Wochentag im Monat? (z.B. „letzter Freitag“)')}
                                        value={data.recurrenceDayPosition ?? ''}
                                        onValueChange={(value) => setData('recurrenceDayPosition', value || null)}
                                    >
                                        <option value="">{t('Automatisch (gleiches Datum)')}</option>
                                        {dayPositions.map((position) => (
                                            <option key={position.value} value={position.value}>
                                                {position.label}
                                            </option>
                                        ))}
                                    </Select>
                                </div>
                                <Text className="text-sm">
                                    {t('Für regelmäßige Termine wie "immer am letzten Freitag des Monats":')}
                                    <br />• {t('Wiederholungstyp: Monatlich')}
                                    <br />• {t('Wochentag: Freitag')}
                                    <br />• {t('Position im Monat: Letzter')}
                                </Text>
                            </>
                        ) : null}

                        <Input
                            label={t('Titel')}
                            descriptionTrailing={t('Optional — ohne Titel erscheint der Name des Meetups.')}
                            placeholder={t('z.B. Einsteigerabend: Wallets einrichten')}
                            value={data.title ?? ''}
                            onChange={(change) => setData('title', change.target.value)}
                            error={errors.title}
                        />

                        {needsOsmHint ? (
                            <Callout icon={MapPinIcon} heading={t('Dieses Event hat noch keinen Kartenort')}>
                                <Callout.Text>
                                    {t(
                                        'Bitte such den Ort einmal heraus — dann finden Besucher ihn auf der Karte statt nur als Text. Passt nichts, lass das Feld leer und beschreib den Ort unten.',
                                    )}
                                </Callout.Text>
                            </Callout>
                        ) : null}

                        <OsmPlacePicker
                            value={data.osmPlace}
                            onChange={(place) => setData('osmPlace', place)}
                            countryCode={osmCountry}
                        />

                        <Input
                            label={t('Ort als Text')}
                            descriptionTrailing={t(
                                'Freitext für Besucher. Auch Details, die ein Kartenpunkt nicht zeigt.',
                            )}
                            placeholder={t('z.B. Hinterzimmer im Café Mustermann')}
                            value={data.location ?? ''}
                            onChange={(change) => setData('location', change.target.value)}
                            error={errors.location}
                        />

                        <TagPicker
                            options={tags}
                            value={data.tagIds}
                            onChange={(ids) => setData('tagIds', ids)}
                            type="meetup_event"
                            createUrl={tagPicker.createUrl}
                            canCreateDirectly={tagPicker.canCreateDirectly}
                            required={tagsRequired}
                            error={errors.tagIds}
                        />

                        <Textarea
                            label={t('Beschreibung')}
                            descriptionTrailing={t('Details über das Event')}
                            rows={6}
                            placeholder={t('Beschreibe das Event...')}
                            value={data.description ?? ''}
                            onChange={(change) => setData('description', change.target.value)}
                            error={errors.description}
                        />

                        <Field>
                            <Field.Label>{t('Event-Link(s)')}</Field.Label>
                            <Field.Description>
                                {t('Höchstens :count Links, z. B. Meetup.com, Luma, eigene Website, Telegram.', {
                                    count: maxLinks,
                                })}
                            </Field.Description>
                            <div className="flex flex-col gap-3">
                                {data.links.map((link, index) => (
                                    <div key={index} className="flex flex-col gap-3 sm:flex-row sm:items-start">
                                        <div className="flex-1">
                                            <Input
                                                type="url"
                                                placeholder="https://example.com"
                                                value={link.url ?? ''}
                                                onChange={(change) => setLink(index, 'url', change.target.value)}
                                                error={errors[`links.${index}.url` as keyof typeof errors]}
                                            />
                                        </div>
                                        <div className="sm:w-56">
                                            <Input
                                                placeholder={t('Bezeichnung (optional)')}
                                                value={link.label ?? ''}
                                                onChange={(change) => setLink(index, 'label', change.target.value)}
                                                error={errors[`links.${index}.label` as keyof typeof errors]}
                                            />
                                        </div>
                                        <Button
                                            type="button"
                                            variant="subtle"
                                            icon={TrashIcon}
                                            aria-label={t('Entfernen')}
                                            onClick={() =>
                                                setData(
                                                    'links',
                                                    data.links.filter((_, at) => at !== index),
                                                )
                                            }
                                        />
                                    </div>
                                ))}
                            </div>
                            {data.links.length < maxLinks ? (
                                <div>
                                    <Button
                                        type="button"
                                        size="sm"
                                        variant="ghost"
                                        icon={PlusIcon}
                                        onClick={() => setData('links', [...data.links, { url: null, label: null }])}
                                    >
                                        {t('Link hinzufügen')}
                                    </Button>
                                </div>
                            ) : null}
                            {errors.links ? <Field.Error message={errors.links} /> : null}
                        </Field>
                    </Fieldset>

                    {series && previewDates.length > 0 ? (
                        <Card className="flex flex-col gap-4">
                            <div className="flex items-center justify-between">
                                <Heading level={2} size="lg">
                                    {t('Vorschau der Termine')}
                                </Heading>
                                <Badge size="lg">{tChoice(':count Event|:count Events', previewDates.length)}</Badge>
                            </div>
                            <ol className="grid max-h-96 grid-cols-1 gap-3 overflow-y-auto md:grid-cols-2 lg:grid-cols-3">
                                {previewDates.map((date, index) => (
                                    <li key={`${date.formatted}-${date.time}`} className="flex items-start gap-3">
                                        <Badge>{index + 1}</Badge>
                                        <div className="min-w-0">
                                            <Text className="text-sm font-semibold">{date.formatted}</Text>
                                            <Text className="text-xs">{t(':time Uhr', { time: date.time })}</Text>
                                        </div>
                                    </li>
                                ))}
                            </ol>
                            {previewDates.length >= 100 ? (
                                <Callout variant="warning">
                                    <Callout.Text>
                                        {t(
                                            'Eine Serie umfasst höchstens 100 Termine. Spätere Termine dieser Serie werden nicht erstellt.',
                                        )}
                                    </Callout.Text>
                                </Callout>
                            ) : null}
                        </Card>
                    ) : null}

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <div className="flex flex-wrap items-center gap-4">
                            <Button variant="ghost" render={<Link href={urls.cancel} />}>
                                {t('Abbrechen')}
                            </Button>
                            {event && urls.cancellation ? (
                                event.cancelled ? (
                                    <>
                                        <StatusBadge tone="warn">{t('Abgesagt')}</StatusBadge>
                                        <Button
                                            type="button"
                                            onClick={() => {
                                                if (
                                                    confirm(
                                                        t(
                                                            'Absage dieses Events wirklich zurücknehmen? Kalender-Abonnenten erhalten die Wiederaufnahme.',
                                                        ),
                                                    )
                                                )
                                                    router.delete(urls.cancellation!);
                                            }}
                                        >
                                            {t('Absage zurücknehmen')}
                                        </Button>
                                    </>
                                ) : (
                                    <Button
                                        type="button"
                                        onClick={() => {
                                            if (
                                                confirm(
                                                    t(
                                                        'Dieses Event wirklich absagen? Kalender-Abonnenten erhalten die Absage.',
                                                    ),
                                                )
                                            )
                                                router.post(urls.cancellation!);
                                        }}
                                    >
                                        {t('Event absagen')}
                                    </Button>
                                )
                            ) : null}
                            {event && urls.destroy ? (
                                <Button
                                    type="button"
                                    variant="danger"
                                    onClick={() => {
                                        if (confirm(t('Bist du sicher, dass du dieses Event löschen möchtest?')))
                                            router.delete(urls.destroy!);
                                    }}
                                >
                                    {t('Event löschen')}
                                </Button>
                            ) : null}
                        </div>
                        <div className="flex items-center gap-4">
                            {status ? <Text className="font-medium">{status}</Text> : null}
                            {processing ? <Text className="text-sm">{t('Wird gespeichert…')}</Text> : null}
                            {series ? (
                                <Modal.Trigger name="confirm-series">
                                    <Button variant="primary" type="button" disabled={processing}>
                                        {t('Serientermine erstellen')}
                                    </Button>
                                </Modal.Trigger>
                            ) : (
                                <Button variant="primary" type="submit">
                                    {event ? t('Event aktualisieren') : t('Event erstellen')}
                                </Button>
                            )}
                        </div>
                    </div>
                </form>

                {series ? (
                    <Modal name="confirm-series" className="min-w-88">
                        <div className="flex flex-col gap-6">
                            <div>
                                <Heading size="lg">{t('Serientermine erstellen?')}</Heading>
                                <Text className="mt-2">
                                    {t('Du bist dabei, mehrere Events zu erstellen.')}
                                    <br />
                                    {t('Falsch angelegte Termine müssen alle händisch wieder gelöscht werden.')}
                                    <br />
                                    <br />
                                    <strong>{t('Bist du sicher, dass die Einstellungen korrekt sind?')}</strong>
                                </Text>
                            </div>
                            <div className="flex justify-end gap-2">
                                <Modal.Close>
                                    <Button variant="ghost">{t('Abbrechen')}</Button>
                                </Modal.Close>
                                <Modal.Close>
                                    <Button variant="primary" disabled={processing} onClick={save}>
                                        {t('Jetzt erstellen')}
                                    </Button>
                                </Modal.Close>
                            </div>
                        </div>
                    </Modal>
                ) : null}
            </div>
        </PublicPage>
    );
}

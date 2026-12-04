import { Button, Field, Heading, Input, Modal, Text } from '@fluxui-dev/react';
import { MagnifyingGlassIcon, MapPinIcon } from '@fluxui-dev/react/icons';
import { Link, router, useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { PlateHeader } from '@/components/plate';
import { Callout } from '@/components/portal/callout';
import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, formGrid, Legend } from '@/components/flux-gaps/fieldset';
import { Pillbox } from '@/components/flux-gaps/pillbox';
import { OsmPlacePicker } from '@/components/portal/osm-place-picker';
import { PublicPage } from '@/layouts/public-page';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { CourseEventFormProps, CourseEventFormValues } from '@/types/pages/course-event-form';
import { requiredMark } from '@/components/portal/required-mark';

/** `courses.create-edit-events`: one date of a course, with its city, map place, link and tags. */
export default function CourseEventForm({
    seo,
    course,
    event,
    form: initial,
    timezone,
    cities,
    countries,
    createdCityId,
    tags,
    tagsRequiredCountries,
    needsOsmHint,
    urls,
}: CourseEventFormProps) {
    const { t } = useTranslator();
    const { status } = useShared();
    const form = useForm<CourseEventFormValues>(initial);
    const { data, setData, errors, processing } = form;
    const [cityDialog, setCityDialog] = useState(false);

    useEffect(() => {
        if (createdCityId !== null) setData('city_id', String(createdCityId));
        // Only a newly picked city changes the choice, not a re-render.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [createdCityId]);

    const countryCode = cities.find((city) => String(city.id) === data.city_id)?.country ?? null;
    const tagsRequired = countryCode !== null && tagsRequiredCountries.includes(countryCode.toLowerCase());
    const save = () => (event ? form.put(urls.submit) : form.post(urls.submit));

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <PlateHeader
                    form
                    description={t('Wann und wo der Kurs stattfindet.')}
                    domain="courseEvents"
                    title={`${event ? t('Event bearbeiten') : t('Neues Event erstellen')}: ${course.name}`}
                />

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        save();
                    }}
                >
                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Event Details')}</Legend>

                        <div className={formGrid}>
                            <Input
                                type="date"
                                required
                                label={t('Startdatum')}
                                badge={requiredMark}
                                descriptionTrailing={t('An welchem Tag beginnt das Event?')}
                                value={data.fromDate}
                                onChange={(change) => setData('fromDate', change.target.value)}
                                error={errors.fromDate}
                            />
                            <Input
                                type="time"
                                required
                                label={t('Startzeit')}
                                badge={requiredMark}
                                descriptionTrailing={`${t('Um wie viel Uhr beginnt das Event?')} (${timezone})`}
                                value={data.fromTime}
                                onChange={(change) => setData('fromTime', change.target.value)}
                                error={errors.fromTime}
                            />
                        </div>
                        <div className={formGrid}>
                            <Input
                                type="date"
                                required
                                label={t('Enddatum')}
                                badge={requiredMark}
                                descriptionTrailing={t('An welchem Tag endet das Event?')}
                                value={data.toDate}
                                onChange={(change) => setData('toDate', change.target.value)}
                                error={errors.toDate}
                            />
                            <Input
                                type="time"
                                required
                                label={t('Endzeit')}
                                badge={requiredMark}
                                descriptionTrailing={`${t('Um wie viel Uhr endet das Event?')} (${timezone})`}
                                value={data.toTime}
                                onChange={(change) => setData('toTime', change.target.value)}
                                error={errors.toTime}
                            />
                        </div>

                        {/* The city comes before the map search: it narrows that search to a country. */}
                        <div className="flex flex-col gap-2">
                            <Combobox
                                label={`${t('Stadt')} *`}
                                description={
                                    <>
                                        {t('In welcher Stadt oder Region findet das Event statt?')}{' '}
                                        <button
                                            type="button"
                                            className="underline underline-offset-2 hover:no-underline"
                                            data-testid="add-city-trigger"
                                            onClick={() => setCityDialog(true)}
                                        >
                                            {t('Stadt nicht dabei?')}
                                        </button>
                                    </>
                                }
                                placeholder={t('Stadt auswählen')}
                                empty={t('No matching city found.')}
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

                        {needsOsmHint ? (
                            <Callout
                                icon={MapPinIcon}
                                heading={t('Dieses Event hat noch keinen Kartenort')}
                                data-testid="osm-missing-hint"
                            >
                                <Callout.Text>
                                    {t(
                                        'Bitte such den Ort einmal heraus — dann finden Besucher ihn auf der Karte statt nur als Text. Passt nichts, lass das Feld leer und beschreib den Ort unten.',
                                    )}
                                </Callout.Text>
                            </Callout>
                        ) : null}

                        {/* Keyed on the country: switching country throws a found place back to the search. */}
                        <OsmPlacePicker
                            key={countryCode ?? 'any'}
                            value={data.osmPlace}
                            onChange={(place) => setData('osmPlace', place)}
                            countryCode={countryCode}
                        />

                        <Input
                            label={t('Ort als Text')}
                            badge={requiredMark}
                            descriptionTrailing={t(
                                'Freitext für Besucher. Auch Details, die ein Kartenpunkt nicht zeigt.',
                            )}
                            placeholder={t('z.B. Hinterzimmer im Café Mustermann')}
                            value={data.location ?? ''}
                            onChange={(change) => setData('location', change.target.value)}
                            error={errors.location}
                        />
                        <Input
                            type="url"
                            required
                            label={t('Link')}
                            badge={requiredMark}
                            descriptionTrailing={t('Link zu weiteren Informationen oder zur Anmeldung')}
                            placeholder="https://example.com"
                            value={data.link ?? ''}
                            onChange={(change) => setData('link', change.target.value)}
                            error={errors.link}
                        />

                        <Pillbox
                            label={tagsRequired ? `${t('Tags')} *` : t('Tags')}
                            placeholder={`${t('Tags wählen')} …`}
                            value={data.tagIds.map(String)}
                            onValueChange={(ids) => setData('tagIds', ids.map(Number))}
                        >
                            {tags.map((tag) => (
                                <Pillbox.Option key={tag.id} value={String(tag.id)}>
                                    {tag.name}
                                </Pillbox.Option>
                            ))}
                        </Pillbox>
                        {errors.tagIds ? <Field.Error message={errors.tagIds} /> : null}
                    </Fieldset>

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <div className="flex flex-wrap items-center gap-4">
                            <Button variant="ghost" render={<Link href={urls.cancel} />}>
                                {t('Abbrechen')}
                            </Button>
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
                            <Button variant="primary" type="submit">
                                {event ? t('Event aktualisieren') : t('Event erstellen')}
                            </Button>
                        </div>
                    </div>
                </form>

                <CityDialog
                    open={cityDialog}
                    onOpenChange={setCityDialog}
                    countries={countries}
                    searchUrl={urls.search}
                    url={urls.cities}
                />
            </div>
        </PublicPage>
    );
}

type Hit = {
    osm_type: string;
    osm_id: number;
    osm_name: string;
    osm_address: string;
    osm_lat: string;
    osm_lon: string;
    category: string | null;
};

type CityDialogProps = {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    countries: CourseEventFormProps['countries'];
    searchUrl: string;
    url: string;
};

/** "Stadt hinzufügen": a city searched on OpenStreetMap, which brings its spelling and position. */
function CityDialog({ open, onOpenChange, countries, searchUrl, url }: CityDialogProps) {
    const { t } = useTranslator();
    const [countryId, setCountryId] = useState<string | null>(null);
    const [query, setQuery] = useState('');
    const [results, setResults] = useState<Hit[]>([]);
    const [searched, setSearched] = useState(false);
    const [searching, setSearching] = useState(false);
    const country = countries.find((option) => String(option.id) === countryId) ?? null;
    const ready = country !== null && query.trim().length >= 2;

    async function search() {
        if (!ready) return;
        setSearching(true);
        try {
            const params = new URLSearchParams({ q: query, country: country.code });
            const response = await fetch(`${searchUrl}?${params}`, { headers: { Accept: 'application/json' } });
            const hits: Hit[] = response.ok ? await response.json() : [];
            setResults(hits.filter((hit) => hit.category === 'place').slice(0, 5));
        } finally {
            setSearched(true);
            setSearching(false);
        }
    }

    function use(hit: Hit) {
        router.post(
            url,
            { newCityCountryId: countryId, osm_name: hit.osm_name, osm_lat: hit.osm_lat, osm_lon: hit.osm_lon },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => {
                    setQuery('');
                    setResults([]);
                    setSearched(false);
                    onOpenChange(false);
                },
            },
        );
    }

    return (
        <Modal name="add-city" flyout open={open} onOpenChange={onOpenChange}>
            <div className="flex flex-col gap-6">
                <div>
                    <Heading size="lg">{t('Stadt hinzufügen')}</Heading>
                    <Text className="mt-2">
                        {t(
                            'Such die Stadt auf OpenStreetMap — Lage und Schreibweise kommen von dort. Danach ist sie oben auswählbar.',
                        )}
                    </Text>
                </div>
                <div data-testid="add-city-country">
                    <Combobox
                        label={t('Land')}
                        placeholder={t('Land auswählen')}
                        value={countryId}
                        onValueChange={setCountryId}
                    >
                        {countries.map((option) => (
                            <Combobox.Option key={option.id} value={String(option.id)}>
                                {option.name}
                            </Combobox.Option>
                        ))}
                    </Combobox>
                </div>
                <Field>
                    <Field.Label>{t('Stadt')}</Field.Label>
                    <div className="flex gap-2">
                        <Input
                            placeholder={t('z.B. Lippstadt')}
                            data-testid="add-city-query"
                            value={query}
                            onChange={(change) => setQuery(change.target.value)}
                            onKeyDown={(key) => {
                                if (key.key === 'Enter') {
                                    key.preventDefault();
                                    void search();
                                }
                            }}
                        />
                        <Button
                            type="button"
                            icon={MagnifyingGlassIcon}
                            data-testid="add-city-search"
                            disabled={!ready || searching}
                            onClick={() => void search()}
                        >
                            {t('Suchen')}
                        </Button>
                    </div>
                </Field>
                {results.length > 0 ? (
                    <div className="flex flex-col gap-1" data-testid="add-city-results">
                        {results.map((hit, index) => (
                            <button
                                key={`${hit.osm_type}-${hit.osm_id}`}
                                type="button"
                                data-testid={`add-city-result-${index}`}
                                className="rounded-md border border-line p-2 text-start hover:bg-surface-raised focus-visible:outline-2 focus-visible:outline-accent-content"
                                onClick={() => use(hit)}
                            >
                                <div className="text-sm font-medium">{hit.osm_name}</div>
                                <div className="text-xs text-ink-muted">{hit.osm_address}</div>
                            </button>
                        ))}
                    </div>
                ) : searched ? (
                    <Callout data-testid="add-city-empty">
                        <Callout.Text>{t('Keine Stadt gefunden. Prüf die Schreibweise oder das Land.')}</Callout.Text>
                    </Callout>
                ) : null}
            </div>
        </Modal>
    );
}

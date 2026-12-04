import { Button, Checkbox, Field, Input, Select, Text } from '@fluxui-dev/react';
import { ArrowUpIcon, LockClosedIcon, MapIcon } from '@fluxui-dev/react/icons';
import { useForm } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { PlateHeader } from '@/components/plate';
import { Callout } from '@/components/portal/callout';
import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, Legend } from '@/components/flux-gaps/fieldset';
import { OsmPlacePicker, type OsmPickerPlace } from '@/components/portal/osm-place-picker';
import { PublicPage } from '@/layouts/public-page';
import { useTranslator } from '@/lib/translation';
import type { CityFormProps, CityFormValues } from '@/types/pages/city-form';

const ISSUES = 'https://github.com/HolgerHatGarKeineNode/einundzwanzig-app/issues';

/**
 * `cities.create` and `cities.edit`: a city with its OpenStreetMap place, coordinates and population. On the edit
 * page the identity fields stay readable but read-only for anyone but the creator, a city steward or an admin.
 */
export default function CityForm({
    seo,
    city,
    form: initial,
    countries,
    regions,
    canEditIdentity,
    duplicateCandidates,
    urls,
}: CityFormProps) {
    const { t, tChoice } = useTranslator();
    const form = useForm<CityFormValues>(initial);
    const { data, setData, errors, processing } = form;
    const locked = !canEditIdentity;
    const lock = locked ? LockClosedIcon : undefined;
    const lockedBy = locked ? 'identity-lock' : undefined;
    const countryRegions = regions.filter((region) => String(region.countryId) === data.country_id);
    const countryCode = countries.find((country) => String(country.id) === data.country_id)?.code ?? null;

    // `updatedOsmPlace()`: a picked place fills the coordinates, and the population where it may be changed, while
    // they are still empty.
    const pickPlace = (place: OsmPickerPlace) =>
        form.setData((values) => {
            if (place.osm_id == null) return { ...values, osmPlace: place };
            return {
                ...values,
                osmPlace: place,
                latitude: values.latitude ?? (place.osm_lat != null ? Number(place.osm_lat) : null),
                longitude: values.longitude ?? (place.osm_lon != null ? Number(place.osm_lon) : null),
                population: locked ? values.population : (values.population ?? place.population ?? null),
            };
        });
    const number = (value: string) => (value === '' ? null : Number(value));

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-3xl flex-col gap-8">
                <PlateHeader
                    form
                    description={t('Name, Lage und Einwohnerzahl der Stadt.')}
                    domain="cities"
                    title={city ? `${t('Edit City')}: ${city.name}` : t('Create City')}
                />

                <form
                    className="flex flex-col gap-8"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        if (city) form.put(urls.submit, { preserveScroll: true });
                        else form.post(urls.submit, { preserveScroll: true });
                    }}
                >
                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Basic Information')}</Legend>
                        {city && locked ? (
                            <Callout
                                id="identity-lock"
                                className="max-w-prose"
                                icon={LockClosedIcon}
                                variant="secondary"
                                heading={t('You can add map data and coordinates to this city')}
                            >
                                <Callout.Text>
                                    {t(
                                        'Pick the OpenStreetMap place or correct the coordinates — both are open to everyone. The name, country, region and population figures stay with the person who added this city and with its stewards, because meetup listings and the BTC Map export are built from them.',
                                    )}
                                </Callout.Text>
                                <Callout.Text>
                                    {t('Found a mistake in one of those?')}{' '}
                                    <a className="underline" href={ISSUES} target="_blank" rel="noreferrer">
                                        {t('Open an issue')}
                                    </a>
                                </Callout.Text>
                            </Callout>
                        ) : null}

                        <div className="flex flex-col gap-3">
                            <Input
                                label={t('Name')}
                                required
                                readOnly={locked}
                                iconTrailing={lock}
                                aria-describedby={lockedBy}
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            {!city && duplicateCandidates.length > 0 ? (
                                <div className="flex flex-col gap-2 rounded-lg border border-warn bg-warn-soft p-4 text-sm text-ink">
                                    <Text className="font-semibold">
                                        {tChoice(
                                            'Es gibt in diesem Land bereits :count Ort dieses Namens.|Es gibt in diesem Land bereits :count Orte dieses Namens.',
                                            duplicateCandidates.length,
                                        )}
                                    </Text>
                                    <ul className="flex flex-col gap-1">
                                        {duplicateCandidates.map((candidate) => (
                                            <li key={candidate.id}>
                                                #{candidate.id}
                                                {candidate.region ? ` · ${candidate.region}` : ''} ·{' '}
                                                {candidate.latitude.toFixed(4)} / {candidate.longitude.toFixed(4)}
                                            </li>
                                        ))}
                                    </ul>
                                    <Checkbox
                                        label={t('Trotzdem als weiteren Ort gleichen Namens anlegen')}
                                        checked={data.confirmDuplicate}
                                        onCheckedChange={(checked) => setData('confirmDuplicate', checked === true)}
                                    />
                                </div>
                            ) : null}
                            {city && errors.name && canEditIdentity ? (
                                <Checkbox
                                    label={t('Trotzdem umbenennen — es ist ein anderer Ort gleichen Namens')}
                                    checked={data.confirmDuplicate}
                                    onCheckedChange={(checked) => setData('confirmDuplicate', checked === true)}
                                />
                            ) : null}
                        </div>

                        {city && locked ? (
                            <Field>
                                <Field.Label>{t('Country')}</Field.Label>
                                <div className="flex h-10 items-center gap-2" aria-describedby="identity-lock">
                                    <img
                                        alt={city.countryCode}
                                        src={`/vendor/blade-flags/country-${city.countryCode}.svg`}
                                        width={24}
                                        height={12}
                                    />
                                    <span className="text-ink">{city.countryName}</span>
                                    <LockClosedIcon variant="micro" className="text-ink-muted" />
                                </div>
                            </Field>
                        ) : (
                            <div className="flex flex-col gap-2">
                                <Combobox
                                    label={t('Country')}
                                    placeholder={t('Select a country')}
                                    required
                                    value={data.country_id}
                                    onValueChange={(id) =>
                                        form.setData((values) => ({ ...values, country_id: id, region_id: null }))
                                    }
                                >
                                    {countries.map((country) => (
                                        <Combobox.Option key={country.id} value={String(country.id)}>
                                            {country.name}
                                        </Combobox.Option>
                                    ))}
                                </Combobox>
                                {errors.country_id ? <Field.Error message={errors.country_id} /> : null}
                            </div>
                        )}

                        <RegionRow
                            state={
                                locked && city?.regionName
                                    ? 'locked-value'
                                    : !data.country_id
                                      ? 'no-country'
                                      : countryRegions.length === 0
                                        ? 'no-catalog'
                                        : locked
                                          ? 'locked-empty'
                                          : 'select'
                            }
                            error={errors.region_id}
                        >
                            {locked && city?.regionName ? (
                                <div className="flex h-10 items-center gap-2" aria-describedby="identity-lock">
                                    <span className="text-ink">{city.regionName}</span>
                                    <LockClosedIcon
                                        variant="micro"
                                        data-region-icon="lock-closed"
                                        className="text-ink-muted"
                                    />
                                </div>
                            ) : !data.country_id ? (
                                <div className="flex h-10 items-center gap-2">
                                    <ArrowUpIcon
                                        variant="micro"
                                        data-region-icon="arrow-up"
                                        className="text-ink-muted"
                                    />
                                    <Text className="text-sm">{t('Pick a country first.')}</Text>
                                </div>
                            ) : countryRegions.length === 0 ? (
                                <div className="flex min-h-10 items-start gap-2 py-2">
                                    <MapIcon variant="micro" data-region-icon="map" className="mt-0.5 text-ink-muted" />
                                    <Text className="max-w-prose text-sm">
                                        {t('No regions have been imported for this country yet.')}{' '}
                                        <a
                                            className="whitespace-nowrap underline"
                                            href={ISSUES}
                                            target="_blank"
                                            rel="noreferrer"
                                        >
                                            {t('Open an issue')}
                                        </a>
                                    </Text>
                                </div>
                            ) : locked ? (
                                <div className="flex h-10 items-center gap-2" aria-describedby="identity-lock">
                                    <Text className="text-sm">{t('— not set')}</Text>
                                    <LockClosedIcon
                                        variant="micro"
                                        data-region-icon="lock-closed"
                                        className="text-ink-muted"
                                    />
                                </div>
                            ) : (
                                <Select
                                    aria-label={t('Region')}
                                    value={data.region_id ?? ''}
                                    onValueChange={(value) => setData('region_id', value || null)}
                                >
                                    <option value="">{t('No region')}</option>
                                    {countryRegions.map((region) => (
                                        <option key={region.id} value={String(region.id)}>
                                            {region.name}
                                        </option>
                                    ))}
                                </Select>
                            )}
                        </RegionRow>

                        <OsmPlacePicker
                            value={data.osmPlace}
                            onChange={pickPlace}
                            countryCode={countryCode}
                            label={t('OpenStreetMap')}
                            description={t(
                                'Optional. Verknüpft die Stadt mit ihrem OpenStreetMap-Eintrag und füllt leere Koordinaten.',
                            )}
                        />
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Coordinates')}</Legend>
                        <div className="grid grid-cols-1 gap-x-4 gap-y-6 sm:grid-cols-2">
                            <Input
                                label={t('Breitengrad')}
                                type="number"
                                step="any"
                                required
                                value={data.latitude ?? ''}
                                onChange={(change) => setData('latitude', number(change.target.value))}
                                error={errors.latitude}
                            />
                            <Input
                                label={t('Longitude')}
                                type="number"
                                step="any"
                                required
                                value={data.longitude ?? ''}
                                onChange={(change) => setData('longitude', number(change.target.value))}
                                error={errors.longitude}
                            />
                        </div>
                        <a
                            className="text-sm underline"
                            href="https://www.mappr.co/latitude-longitude-finder/"
                            target="_blank"
                            rel="noreferrer"
                        >
                            https://www.mappr.co/latitude-longitude-finder/
                        </a>
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Demographics')}</Legend>
                        {city ? (
                            <Text className="max-w-prose text-sm">
                                {t(
                                    'The BTC Map export uses the population figure together with the year and the city boundary. An empty year hides this city’s meetups from the export.',
                                )}
                            </Text>
                        ) : null}
                        <div className="grid grid-cols-1 gap-x-4 gap-y-6 sm:grid-cols-2">
                            <Input
                                label={t('Population')}
                                type="number"
                                readOnly={locked}
                                iconTrailing={lock}
                                aria-describedby={lockedBy}
                                value={data.population ?? ''}
                                onChange={(change) => setData('population', number(change.target.value))}
                                error={errors.population}
                            />
                            <Input
                                label={t('Population Date')}
                                placeholder="e.g. 2024"
                                readOnly={locked}
                                iconTrailing={lock}
                                aria-describedby={lockedBy}
                                value={data.population_date ?? ''}
                                onChange={(change) => setData('population_date', change.target.value || null)}
                                error={errors.population_date}
                            />
                        </div>
                    </Fieldset>

                    {/* One action bar on every form: cancel left, the primary action right. */}
                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button href={urls.index} variant="ghost">
                            {t('Cancel')}
                        </Button>
                        <Button type="submit" variant="primary" disabled={processing}>
                            {city ? t('Update City') : t('Create City')}
                        </Button>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

/** One of the region field's five states; `data-region-row` names the state, as on the PHP page. */
function RegionRow({ state, error, children }: { state: string; error?: string; children: ReactNode }) {
    const { t } = useTranslator();
    return (
        <Field data-region-row={state}>
            <Field.Label>{t('Region')}</Field.Label>
            {children}
            {error ? <Field.Error message={error} /> : null}
        </Field>
    );
}

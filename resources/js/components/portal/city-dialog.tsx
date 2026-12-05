import { Button, Checkbox, Field, Heading, Input, Modal, Text } from '@fluxui-dev/react';
import { ExclamationTriangleIcon, MagnifyingGlassIcon } from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';
import { useState } from 'react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { Callout } from '@/components/portal/callout';
import { useTranslator } from '@/lib/translation';

/** One settlement the search offers. */
type Hit = { osm_type: string; osm_id: number; osm_name: string | null; osm_address: string | null };

/** A same-named city in the country, listed before a second one is created. */
export type CityDuplicate = { id: number; latitude: number; longitude: number };

type CityDialogProps = {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    countries: { id: number; name: string }[];
    /** GET searches (`searchCity`), POST picks a hit by its index (`chooseCity` / `useCity`). */
    url: string;
    placeholder: string;
    /** The meetup forms only: a pick whose name the country already has waits for a confirmation. */
    duplicates?: CityDuplicate[] | null;
};

/**
 * "Stadt hinzufügen": a town searched on OpenStreetMap, which brings its spelling and position. The server searches
 * again on a pick and takes the hit by its index, so the browser never supplies a city's data.
 */
export function CityDialog({ open, onOpenChange, countries, url, placeholder, duplicates }: CityDialogProps) {
    const { t, tChoice } = useTranslator();
    const [countryId, setCountryId] = useState<string | null>(null);
    const [query, setQuery] = useState('');
    const [results, setResults] = useState<Hit[]>([]);
    const [searched, setSearched] = useState(false);
    const [failed, setFailed] = useState(false);
    const [busy, setBusy] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [pending, setPending] = useState<number | null>(null);
    const [confirmed, setConfirmed] = useState(false);
    // A pick names the search that listed it, as the old component's locked results did, not what was typed since.
    const [searchedFields, setSearchedFields] = useState({ newCityCountryId: countryId, newCityQuery: query });

    function reset() {
        setQuery('');
        setResults([]);
        setSearched(false);
        setFailed(false);
        setErrors({});
        setPending(null);
        setConfirmed(false);
    }

    async function search() {
        setBusy(true);
        setPending(null);
        setConfirmed(false);
        try {
            const params = new URLSearchParams({ newCityCountryId: countryId ?? '', newCityQuery: query });
            const response = await fetch(`${url}?${params}`, { headers: { Accept: 'application/json' } });
            if (response.status === 422) {
                const body: { errors: Record<string, string[]> } = await response.json();
                setErrors(Object.fromEntries(Object.entries(body.errors).map(([key, list]) => [key, list[0]])));
                return;
            }
            const found: { results: Hit[]; failed: boolean } = response.ok
                ? await response.json()
                : { results: [], failed: true };
            setErrors({});
            setSearchedFields({ newCityCountryId: countryId, newCityQuery: query });
            setResults(found.results);
            setFailed(found.failed);
            setSearched(true);
        } finally {
            setBusy(false);
        }
    }

    function choose(index: number, confirm: boolean) {
        if (index !== pending) setConfirmed(false);
        setPending(index);
        router.post(
            url,
            { ...searchedFields, index, confirmDuplicateCity: confirm },
            {
                preserveScroll: true,
                preserveState: true,
                onError: (failure) => setErrors(failure),
                onSuccess: (page) => {
                    if (page.props.createdCityId == null) return;
                    reset();
                    onOpenChange(false);
                },
            },
        );
    }

    const waiting = pending !== null && duplicates && duplicates.length > 0 ? duplicates : null;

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
                <div className="flex flex-col gap-2" data-testid="add-city-country">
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
                    {errors.newCityCountryId ? <Field.Error message={errors.newCityCountryId} /> : null}
                </div>
                <Field>
                    <Field.Label>{t('Stadt')}</Field.Label>
                    <div className="flex gap-2">
                        <Input
                            placeholder={placeholder}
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
                            disabled={busy}
                            onClick={() => void search()}
                        >
                            {t('Suchen')}
                        </Button>
                    </div>
                    {errors.newCityQuery ? <Field.Error message={errors.newCityQuery} /> : null}
                </Field>
                {failed ? (
                    <Callout variant="danger" icon={ExclamationTriangleIcon} data-testid="add-city-unavailable">
                        <Callout.Text>
                            {t('OpenStreetMap ist gerade nicht erreichbar. Versuch es später noch einmal.')}
                        </Callout.Text>
                    </Callout>
                ) : results.length > 0 ? (
                    <>
                        <div className="flex flex-col gap-1" data-testid="add-city-results">
                            {results.map((hit, index) => (
                                <button
                                    key={`${hit.osm_type}-${hit.osm_id}`}
                                    type="button"
                                    data-testid={`add-city-result-${index}`}
                                    className="min-h-11 rounded-md border border-line p-2 text-start hover:bg-surface-raised focus-visible:outline-2 focus-visible:outline-accent-content"
                                    onClick={() => choose(index, index === pending && confirmed)}
                                >
                                    <div className="text-sm font-medium">{hit.osm_name}</div>
                                    <div className="text-xs text-ink-muted">{hit.osm_address}</div>
                                </button>
                            ))}
                        </div>
                        {waiting ? (
                            <Callout variant="warning" icon={ExclamationTriangleIcon}>
                                <Callout.Heading>
                                    {tChoice(
                                        'Es gibt in diesem Land bereits :count Ort dieses Namens.|Es gibt in diesem Land bereits :count Orte dieses Namens.',
                                        waiting.length,
                                    )}
                                </Callout.Heading>
                                <Callout.Text>
                                    <ul className="flex flex-col gap-1">
                                        {waiting.map((candidate) => (
                                            <li key={candidate.id}>
                                                #{candidate.id} · {candidate.latitude.toFixed(4)} /{' '}
                                                {candidate.longitude.toFixed(4)}
                                            </li>
                                        ))}
                                    </ul>
                                </Callout.Text>
                                <Checkbox
                                    label={t('Trotzdem als weiteren Ort gleichen Namens anlegen')}
                                    checked={confirmed}
                                    onCheckedChange={(checked) => setConfirmed(checked === true)}
                                />
                                <div>
                                    <Button
                                        type="button"
                                        variant="primary"
                                        disabled={!confirmed}
                                        onClick={() => choose(pending!, true)}
                                    >
                                        {t('Stadt erstellen')}
                                    </Button>
                                </div>
                            </Callout>
                        ) : null}
                    </>
                ) : searched ? (
                    <Callout data-testid="add-city-empty">
                        <Callout.Text>{t('Keine Stadt gefunden. Prüf die Schreibweise oder das Land.')}</Callout.Text>
                    </Callout>
                ) : null}
            </div>
        </Modal>
    );
}

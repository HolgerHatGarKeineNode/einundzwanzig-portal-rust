import { Button, Field, Input } from '@fluxui-dev/react';
import { MagnifyingGlassIcon, XCircleIcon } from '@fluxui-dev/react/icons';
import { useState } from 'react';

import { Callout } from '@/components/portal/callout';
import { useTranslator } from '@/lib/translation';

/** The columns a chosen place carries onwards, as the old picker's `$place`. Empty when nothing is chosen. */
export type OsmPickerPlace = {
    osm_type?: 'node' | 'way' | 'relation' | null;
    osm_id?: number | null;
    osm_name?: string | null;
    osm_address?: string | null;
    osm_lat?: number | string | null;
    osm_lon?: number | string | null;
    wikidata?: string | null;
    wikipedia?: string | null;
    population?: number | null;
};

/** One hit of `GET /osm/search`. Importance and category rank the search and stay out of the chosen place. */
type Hit = Required<Omit<OsmPickerPlace, 'osm_type' | 'osm_id'>> & {
    osm_type: 'node' | 'way' | 'relation';
    osm_id: number;
    importance: number | null;
    category: string | null;
};

type Props = {
    value: OsmPickerPlace;
    onChange: (place: OsmPickerPlace) => void;
    /** ISO 3166-1 alpha-2; limits the search to one country. */
    countryCode?: string | null;
    label?: string;
    description?: string;
    /**
     * The city forms (a77ffed): the pick is their only source of coordinates, so an outage says so instead of reading
     * as "nothing found", and the copy never points to a text field.
     */
    required?: boolean;
    error?: string;
};

/**
 * The old `<livewire:osm.place-picker>`: searches OpenStreetMap on Enter or the button, offers up to five hits and
 * hands the chosen one's columns to `onChange`. The search runs on the server, which identifies itself to Nominatim,
 * caches and keeps to its one request per second.
 */
export function OsmPlacePicker({
    value,
    onChange,
    countryCode = null,
    label,
    description,
    required = false,
    error,
}: Props) {
    const { t } = useTranslator();
    label ??= t('Ort auf der Karte');
    description ??= required
        ? t('Suche den Ort auf OpenStreetMap. Die Koordinaten setzen wir aus dem Treffer.')
        : t('Optional. Ein Kartenort macht das Event auffindbar; für „wird noch bekannt gegeben" reicht das Textfeld.');
    const [query, setQuery] = useState('');
    const [results, setResults] = useState<Hit[]>([]);
    const [searched, setSearched] = useState(false);
    const [searching, setSearching] = useState(false);
    const [failed, setFailed] = useState(false);

    async function search() {
        setSearched(true);
        setFailed(false);
        if (query.trim().length < 3) {
            setResults([]);
            return;
        }

        const params = new URLSearchParams({ q: query });
        if (countryCode) params.set('country', countryCode);
        if (required) params.set('required', '1');
        setSearching(true);
        try {
            const response = await fetch(`/osm/search?${params}`, { headers: { Accept: 'application/json' } });
            setResults(response.ok ? ((await response.json()) as Hit[]) : []);
            setFailed(required && !response.ok);
        } catch {
            setResults([]);
            setFailed(required);
        } finally {
            setSearching(false);
        }
    }

    function choose(hit: Hit) {
        onChange({
            osm_type: hit.osm_type,
            osm_id: hit.osm_id,
            osm_name: hit.osm_name,
            osm_address: hit.osm_address,
            osm_lat: hit.osm_lat,
            osm_lon: hit.osm_lon,
            wikidata: hit.wikidata,
            wikipedia: hit.wikipedia,
            population: hit.population,
        });
        setResults([]);
        setQuery('');
        setSearched(false);
        setFailed(false);
    }

    return (
        <Field>
            <Field.Label>{label}</Field.Label>

            {value.osm_id ? (
                <div
                    className="flex items-start justify-between gap-4 rounded-lg border border-line p-3"
                    data-testid="osm-chosen"
                >
                    <div className="min-w-0 wrap-anywhere">
                        <div className="font-medium">{value.osm_name}</div>
                        <div className="mt-0.5 text-xs text-ink-muted">{value.osm_address}</div>
                        <div className="mt-1 text-xs text-ink-muted">
                            OSM {value.osm_type}/{value.osm_id}
                        </div>
                    </div>
                    <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                            onChange({});
                            setFailed(false);
                        }}
                        data-testid="osm-clear"
                    >
                        {t('Entfernen')}
                    </Button>
                </div>
            ) : (
                <>
                    <div className="flex gap-2">
                        <Input
                            icon={MagnifyingGlassIcon}
                            aria-label={label}
                            placeholder={required ? t('z.B. Berlin') : t('z.B. Café Mustermann, Hauptstr. 1')}
                            value={query}
                            onValueChange={(next) => setQuery(String(next))}
                            onKeyDown={(event) => {
                                if (event.key !== 'Enter') return;
                                event.preventDefault();
                                void search();
                            }}
                            data-testid="osm-query"
                        />
                        <Button
                            type="button"
                            loading={searching}
                            onClick={() => void search()}
                            data-testid="osm-search"
                        >
                            {t('Suchen')}
                        </Button>
                    </div>

                    {results.length > 0 ? (
                        <div className="mt-2 flex flex-col gap-1" data-testid="osm-results">
                            {results.map((hit, index) => (
                                <button
                                    type="button"
                                    key={`${hit.osm_type}-${hit.osm_id}`}
                                    onClick={() => choose(hit)}
                                    data-testid={`osm-result-${index}`}
                                    className="rounded-md border border-line p-2 text-start hover:bg-surface-raised focus-visible:outline-2 focus-visible:outline-accent-content"
                                >
                                    <div className="text-sm font-medium">{hit.osm_name}</div>
                                    <div className="text-xs text-ink-muted">{hit.osm_address}</div>
                                </button>
                            ))}
                        </div>
                    ) : searched && !searching && failed ? (
                        <Callout variant="danger" icon={XCircleIcon} className="mt-2" data-testid="osm-unavailable">
                            <Callout.Text>
                                {t('OpenStreetMap ist gerade nicht erreichbar. Versuch es später noch einmal.')}
                            </Callout.Text>
                        </Callout>
                    ) : searched && !searching ? (
                        <Callout className="mt-2" data-testid="osm-empty">
                            <Callout.Text>
                                {required
                                    ? t('Keine Stadt gefunden.')
                                    : t(
                                          'Nichts gefunden. Trag den Ort einfach als Text ein — das Feld darunter genügt.',
                                      )}
                            </Callout.Text>
                        </Callout>
                    ) : null}
                </>
            )}

            {error ? <Field.Error message={error} /> : null}
            <Field.Description>{description}</Field.Description>
        </Field>
    );
}

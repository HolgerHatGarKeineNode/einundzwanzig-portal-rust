import { ArrowTopRightOnSquareIcon } from '@fluxui-dev/react/icons';

import { useTranslator } from '@/lib/translation';
import type { OsmPlace as Place } from '@/types/pages/shared';

/**
 * The old `<x-osm-place>`: the map name wins over the free text; it links to the OpenStreetMap object only for a
 * real node, way or relation. `showAddress` adds the resolved address and the free text when it says something the
 * map name does not (a room, a side entrance).
 */
export function OsmPlace({ place, showAddress = false }: { place: Place; showAddress?: boolean }) {
    const { t } = useTranslator();
    const name = place.osm_name || place.location;
    if (!name) return null;

    const href =
        place.osm_type && place.osm_id ? `https://www.openstreetmap.org/${place.osm_type}/${place.osm_id}` : null;
    const extra = showAddress && place.location && place.osm_name && place.location !== place.osm_name;

    return (
        <div className="min-w-0 wrap-anywhere">
            {href ? (
                <a
                    href={href}
                    target="_blank"
                    rel="noopener noreferrer"
                    aria-label={t(':place auf OpenStreetMap öffnen', { place: name })}
                    className="inline-flex items-baseline gap-1 rounded-sm font-medium text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                >
                    <span>{name}</span>
                    <ArrowTopRightOnSquareIcon variant="micro" className="size-3.5 shrink-0 self-center" />
                </a>
            ) : (
                <span className="font-medium">{name}</span>
            )}
            {showAddress && place.osm_address ? (
                <div className="line-clamp-2 text-sm text-ink-muted">{place.osm_address}</div>
            ) : null}
            {extra ? <div className="text-sm text-ink-muted">{place.location}</div> : null}
        </div>
    );
}

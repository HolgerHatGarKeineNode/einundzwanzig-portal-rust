import { router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import type { RegionChooser as Chooser } from '@/types/pages/shared';

/** The old `region.chooser`: a searchable list of the country's regions; picking one goes to its URL. */
export function RegionChooser({ chooser, className }: { chooser: Chooser | null; className?: string }) {
    if (chooser === null || chooser.regions.length === 0) return null;

    return (
        <Combobox
            aria-label="Region"
            placeholder="Alle Regionen"
            value={chooser.selected}
            onValueChange={(code) => router.visit(code ? (chooser.urls[code] ?? chooser.allUrl) : chooser.allUrl)}
            empty="Keine Region gefunden"
            className={className}
        >
            {chooser.regions.map((region) => (
                <Combobox.Option key={region.code} value={region.code}>
                    {region.name}
                </Combobox.Option>
            ))}
        </Combobox>
    );
}

import { router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { useTranslator } from '@/lib/translation';
import type { RegionChooser as Chooser } from '@/types/pages/shared';

/** The old `region.chooser`: a searchable list of the country's regions; picking one goes to its URL. */
export function RegionChooser({ chooser, className }: { chooser: Chooser | null; className?: string }) {
    const { t } = useTranslator();
    if (chooser === null || chooser.regions.length === 0) return null;

    return (
        <Combobox
            aria-label={t('Region')}
            placeholder={t('Alle Regionen')}
            value={chooser.selected}
            onValueChange={(code) => router.visit(code ? (chooser.urls[code] ?? chooser.allUrl) : chooser.allUrl)}
            empty={t('No region found')}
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

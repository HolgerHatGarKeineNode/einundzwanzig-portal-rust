/**
 * Handler contract for `Cities/Index` (`cities.index`, `cities.index-region`), derived from the old
 * `livewire/cities/index.blade.php`. Conventions in `./shared.ts`.
 */

import type { PageProps, Paginated, RegionChooser } from './shared';

export type CityRow = {
    id: number;
    name: string;
    country: string | null;
    region: string | null;
    population: number | null;
    /** As stored, `2023-12-31` style; shown in brackets after the number. */
    population_date: string | null;
    /** Name of the creating user; the list shows the first 30 characters. */
    created_by: string | null;
    edit_url: string | null;
};

export type CitiesIndexProps = PageProps<{
    cities: Paginated<CityRow>;
    search: string;
    regionName: string | null;
    regionChooser: RegionChooser | null;
    /** `cities.create` for a signed-in viewer. */
    createUrl: string | null;
}>;

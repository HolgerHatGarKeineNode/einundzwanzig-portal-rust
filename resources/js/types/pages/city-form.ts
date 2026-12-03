import type { OsmPickerPlace } from '@/components/portal/osm-place-picker';

import type { PageProps } from './shared';

/** The form's fields, named as the PHP components' public properties. */
export type CityFormValues = {
    name: string;
    country_id: string | null;
    region_id: string | null;
    osmPlace: OsmPickerPlace;
    latitude: number | null;
    longitude: number | null;
    population: number | null;
    population_date: string | null;
    confirmDuplicate: boolean;
};

/** What the edit page shows of the city besides its fields. */
export type FormCity = {
    id: number;
    name: string;
    countryName: string;
    countryCode: string;
    regionName: string | null;
};

/** A same-named place in the chosen country, listed back after a failed save. */
export type DuplicateCandidate = {
    id: number;
    region: string | null;
    latitude: number;
    longitude: number;
};

export type CityFormProps = PageProps<{
    /** `null` on the create page. */
    city: FormCity | null;
    form: CityFormValues;
    countries: { id: number; name: string; code: string }[];
    regions: { id: number; countryId: number; name: string }[];
    canEditIdentity: boolean;
    duplicateCandidates: DuplicateCandidate[];
    urls: { submit: string; index: string };
}>;

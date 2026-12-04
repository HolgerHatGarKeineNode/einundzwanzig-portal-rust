import type { OsmPickerPlace } from '@/components/portal/osm-place-picker';
import type { TagPickerOption } from '@/components/portal/tag-picker';

import type { PageProps } from './shared';

/** The form's fields, named as the PHP component's public properties. */
export type CourseEventFormValues = {
    fromDate: string;
    fromTime: string;
    toDate: string;
    toTime: string;
    city_id: string | null;
    location: string | null;
    link: string | null;
    tagIds: number[];
    osmPlace: OsmPickerPlace;
};

export type CourseEventFormProps = PageProps<{
    course: { id: number; name: string };
    /** `null` on the create page. */
    event: { id: number } | null;
    form: CourseEventFormValues;
    timezone: string;
    cities: { id: number; label: string; country: string }[];
    countries: { id: number; name: string; code: string }[];
    /** The city the "Stadt hinzufügen" flyout just picked or created. */
    createdCityId: number | null;
    tags: TagPickerOption[];
    tagPicker: { createUrl: string | null; canCreateDirectly: boolean };
    tagsRequiredCountries: string[];
    needsOsmHint: boolean;
    urls: { submit: string; cancel: string; destroy: string | null; cities: string; search: string };
}>;

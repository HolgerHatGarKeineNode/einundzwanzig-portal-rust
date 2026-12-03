import type { SeoProps } from './shared';
import type { TagPickerOption } from '@/components/portal/tag-picker';

/** One row of the link list, as the PHP component's `$links`. Blank rows are dropped on save. */
export type EventFormLink = {
    url: string | null;
    label: string | null;
};

/** The six OpenStreetMap columns of the picked place, or an empty object when there is none. */
export type EventFormOsmPlace = {
    osm_type?: 'node' | 'way' | 'relation' | null;
    osm_id?: number | null;
    osm_name?: string | null;
    osm_address?: string | null;
    osm_lat?: number | string | null;
    osm_lon?: number | string | null;
};

/** The form's fields, named as the PHP component's public properties. Dates are `Y-m-d`, times `H:i`. */
export type EventFormValues = {
    startDate: string;
    startTime: string;
    endTime: string | null;
    title: string | null;
    location: string | null;
    description: string | null;
    links: EventFormLink[];
    tagIds: number[];
    osmPlace: EventFormOsmPlace;
    seriesMode: boolean;
    endDate: string | null;
    recurrenceType: 'weekly' | 'monthly' | 'daily' | 'yearly' | 'custom' | null;
    recurrenceDayOfWeek: string | null;
    recurrenceDayPosition: string | null;
};

export type EventFormChoice = {
    value: string;
    label: string;
};

/** `meetups.create-edit-events`: create mode has `event: null`, edit mode the stored event. */
export type MeetupEventFormProps = {
    seo: SeoProps;
    meetup: { id: number; name: string };
    event: { id: number; cancelled: boolean; in_series: boolean } | null;
    form: EventFormValues;
    /** The user's timezone, in which the form's dates and times are entered. */
    timezone: string;
    tags: TagPickerOption[];
    /** `createUrl` takes the typed name; `canCreateDirectly` is false while only suggestions are allowed. */
    tagPicker: { createUrl: string | null; canCreateDirectly: boolean };
    tagsRequired: boolean;
    /** The meetup's country, which narrows the place search. */
    osmCountry: string | null;
    needsOsmHint: boolean;
    maxLinks: number;
    recurrenceTypes: EventFormChoice[];
    daysOfWeek: EventFormChoice[];
    dayPositions: EventFormChoice[];
    /** Only sent by the partial reload that previews a series. */
    previewDates?: { formatted: string; time: string }[];
    urls: {
        submit: string;
        cancel: string;
        destroy: string | null;
        cancellation: string | null;
        /** This page; the series preview reloads it with the series fields as query. */
        preview: string;
    };
};

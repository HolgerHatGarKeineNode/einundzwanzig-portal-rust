/**
 * Handler contract for the meetup pages: `Meetups/Index`, `Meetups/Map`, `Meetups/Landingpage`, `Meetups/Event`.
 * Derived from the old `livewire/meetups/{index,map,landingpage,landingpage-event}.blade.php`. Conventions are in
 * `./shared.ts`.
 */

import type {
    CalendarStream,
    LocalMoment,
    MeetupLinks,
    NostrCalendarAddress,
    OsmPlace,
    PageProps,
    Paginated,
    RegionChooser,
} from './shared';

/** One row of the meetup list (`meetups.index`, `meetups.index-all`, `meetups.index-region`). */
export type MeetupRow = MeetupLinks & {
    id: number;
    name: string;
    /** The name without a leading "Einundzwanzig": the link text; aria-label and title keep `name`. */
    short_name: string;
    slug: string;
    /** `meetups.landingpage` in the meetup's own country. */
    url: string;
    /** The `logo` media's `thumb` conversion; null falls back to the portal mark, as `android-chrome-512x512.png` did. */
    logo: string | null;
    is_active: boolean;
    /** `city | country | region` line; all three null when the meetup has no city. */
    city: string | null;
    country: string | null;
    region: string | null;
    last_event_at: LocalMoment | null;
    /** Only a FUTURE next date; the old view hid a past one (`isFuture()`). */
    next_event: {
        id: number;
        url: string;
        start: LocalMoment;
        /** The event's own title; null when it has none. */
        title: string | null;
        /** 0 when the viewer may not see attendees, as the old list counted nothing then. */
        attendees: number;
        might_attendees: number;
    } | null;
    /** URLs, null when the viewer may not: edit for leaders, creators, super-admins and stewards; new date for leaders. */
    edit_url: string | null;
    create_event_url: string | null;
};

export type MeetupsIndexProps = PageProps<{
    /** `country` = /meetups, `all` = /all-meetups, `region` = /{region}/meetups. */
    scope: 'country' | 'all' | 'region';
    /** Sorted as before: dates in the future first, then by next start, nulls last. 15 per page. */
    meetups: Paginated<MeetupRow>;
    /** The `?search=` term, filtered on the meetup name. */
    search: string;
    /** Name of the region in the URL; null outside `/{region}/meetups`. */
    regionName: string | null;
    regionChooser: RegionChooser | null;
    calendar: CalendarStream;
    /** `meetups.create`, only for a signed-in viewer. */
    createUrl: string | null;
    /** `meetups.index` of the country, the way out of an empty region. */
    countryUrl: string;
}>;

/** What a map popup shows; the old `components/meetup-popup.blade.php`. */
export type MapMeetup = MeetupLinks & {
    id: number;
    name: string;
    slug: string;
    url: string;
    is_active: boolean;
    latitude: number;
    longitude: number;
    last_event_at: LocalMoment | null;
    /** Full text; the popup shows the first 100 characters. */
    intro: string | null;
    next_event:
        | (OsmPlace & {
              url: string;
              start: LocalMoment;
              title: string | null;
              attendees: number;
              might_attendees: number;
          })
        | null;
};

export type MeetupsMapProps = PageProps<{
    /** `country` = /map, `world` = /map-world, `region` = /{region}/map. */
    scope: 'country' | 'world' | 'region';
    /** The country's coordinates (fallback 51.165691, 10.451526); the world map uses 20, 10. */
    center: { latitude: number; longitude: number };
    /** 6 for a country or region, 3 for the world. */
    zoom: number;
    regionChooser: RegionChooser | null;
    meetups: MapMeetup[];
}>;

/** One card under "Kommende Veranstaltungen". */
export type UpcomingEvent = OsmPlace & {
    id: number;
    url: string;
    start: LocalMoment;
    /** The event's own title; an untitled card keeps the date alone. */
    title: string | null;
    /** Full text; the card shows the first 100 characters. */
    description: string | null;
    /** Non-null when the date belongs to a series: shows the "Serie" badge. */
    recurrence_group: string | null;
    /** Counts are null when the viewer may not see attendees; they include linked Nostr RSVPs. */
    attendees: number | null;
    might_attendees: number | null;
    /** Nostr RSVPs of keys linked to no account, shown as "+N via Nostr". */
    nostr_attendees: number | null;
    nostr_might_attendees: number | null;
    /** Leader actions; null for everyone else. */
    edit_url: string | null;
    delete_url: string | null;
};

export type MeetupsLandingpageProps = PageProps<{
    meetup: MeetupLinks & {
        id: number;
        name: string;
        slug: string;
        /** The `logo` media's `thumb`, else the original file; null falls back to the portal mark. */
        logo: string | null;
        city: string | null;
        country: string | null;
        /** Markdown rendered to HTML, see `./shared.ts`. */
        intro_html: string | null;
        /** `bitcoin`, `einundzwanzig`, free text, or null. */
        community: string | null;
        /** Coordinates of the meetup's city; null hides the location map. */
        latitude: number | null;
        longitude: number | null;
        nostrAddress: NostrCalendarAddress;
    };
    events: UpcomingEvent[];
    /** The viewer leads this meetup. */
    leadByMe: boolean;
    editUrl: string | null;
    createEventUrl: string | null;
    /** The dates go out on Nostr and the viewer may switch that off in the settings behind `editUrl`. */
    nostrPublishingNotice: boolean;
    calendar: CalendarStream;
}>;

export type Attendee = {
    id: number;
    /** The signed-in user who answered; null for a guest who typed a name. */
    user: { id: number; name: string; profile_photo_url: string | null } | null;
    name: string;
};

export type MeetupsEventProps = PageProps<{
    meetup: {
        id: number;
        name: string;
        slug: string;
        url: string;
        logo: string | null;
        city: string | null;
        country: string | null;
    };
    event: OsmPlace & {
        id: number;
        start: LocalMoment;
        /** The event's own title; the page heads an untitled event with the meetup's name. */
        title: string | null;
        description: string | null;
        link: string | null;
        recurrence_group: string | null;
        osm_lat: number | null;
        osm_lon: number | null;
        nostrAddress: NostrCalendarAddress;
    };
    /** The meetup has RSVP switched on. */
    rsvpEnabled: boolean;
    /** Lists are public; when false only the viewer and leaders see them. */
    attendeesPublic: boolean;
    canSeeAttendees: boolean;
    /** The viewer's own answer, from the session or the account. */
    willShowUp: boolean;
    perhapsShowUp: boolean;
    /** Prefilled name: the account's, or what a guest typed before. */
    name: string;
    /** The portal lists with the Nostr RSVPs of linked accounts merged in. */
    attendees: Attendee[];
    mightAttendees: Attendee[];
    /** Nostr RSVPs of keys linked to no account, only counted; 0 when the viewer may not see attendees. */
    nostrAttendees: number;
    nostrMightAttendees: number;
    /** POST target of the three RSVP buttons; the body is `{ name, answer: 'yes' | 'maybe' | 'no' }`. */
    rsvpUrl: string;
    calendar: CalendarStream;
}>;

import type { Translations } from '@/lib/translation';

/**
 * The handler contract, shared part. Every public page's props are typed under `resources/js/types/pages/`; a Rust
 * handler mirrors these shapes 1:1 with serde. They are derived from the old portal's Volt components, so the field
 * names follow the old code:
 *
 * - Fields of a record (meetup, event, course, ...) are snake_case, as in the old models and the public API.
 * - Page-level props are camelCase, as the old Livewire public properties were (`leadByMe`, `canSeeAttendees`).
 * - `T | null` means the key is always present and may be null. An optional key (`?:`) is never used, so a handler
 *   cannot drift by forgetting a field.
 * - URLs are absolute paths or absolute URLs the server built (`route(...)` in the old code). The frontend never
 *   assembles a route itself; that keeps country, region and slug rules in one place, the server.
 * - Markdown arrives as HTML the server rendered (`*_html`): CommonMark, raw HTML escaped, soft line breaks as
 *   `<br>`. The old `<x-markdown>` with `whitespace-pre-wrap` kept single line breaks visible; `<br>` does the same
 *   without the stray blank lines pre-wrap adds between block tags.
 * - Plain text that the old views shortened with `Str::limit` arrives in full; `limit()` in `@/lib/format` applies
 *   the same rule, so the cut stays identical and lives in one place.
 */

/**
 * A moment in the viewer's timezone, after the old `App\Support\Carbon`: `iso` carries the offset of the zone the
 * SetTimezone middleware resolved (`2027-09-12T18:00:00+02:00`), `zone` its abbreviation at that moment (`CEST`).
 * The frontend only slices: `Y-m-d`, `H:i` and `Y-m-d H:i (CEST)` come out byte for byte as before, with no locale
 * and no timezone maths in the browser, so server and client render the same string.
 */
export type LocalMoment = {
    iso: string;
    zone: string;
};

/**
 * What ralphjsmit/laravel-seo printed, computed by the server per page (title, description and image may be
 * overridden by the record, as `SeoTrait` did). `<SeoHead>` renders it; nothing is derived on the client.
 */
export type SeoProps = {
    title: string;
    description: string;
    /** Config fallback `einundzwanzig`. */
    author: string;
    /** Absolute URL; the config fallback is `/img/social.jpg`. */
    image: string;
    /** Only known for local images; null for an external URL. */
    imageWidth: number | null;
    imageHeight: number | null;
    /** The current URL; also the canonical, as in the old output. */
    url: string;
    canonical: string;
    siteName: string;
    /** `_einundzwanzig_` without the @; the server adds it as the old package did. */
    twitterSite: string;
    /** `de_DE` style, for og:locale. */
    locale: string;
    /** Always `website` on these pages. */
    type: string;
    /** Default `max-snippet:-1,max-image-preview:large,max-video-preview:-1`. */
    robots: string;
    /** `summary_large_image` for an external image or a ratio of 1.5 and up, otherwise `summary`. */
    twitterCard: 'summary' | 'summary_large_image';
};

export type AuthUser = {
    id: number;
    name: string;
    profile_photo_url: string | null;
    /** Null for an account without an npub (Lightning only). */
    npub: string | null;
    /** `npub1abcd…wxyz`, for the user menu. */
    short_npub: string | null;
};

/**
 * Props every Inertia response carries (`HandleInertiaRequests::share`): what the public pages need from the shell.
 * The app name is `appName`, so a page may have a `name` prop of its own (`Meetups/Event`).
 */
export type SharedProps = {
    appName: string;
    status: string | null;
    /** `can`: the gates behind the editorial and board links (`TagEditorGate`, `BoardGate`); absent for guests. */
    auth: { user: AuthUser | null; can?: { moderateTags: boolean; reviewWebhooks: boolean } };
    /** Lowercase ISO code of the country in the URL, `de` without one. */
    country: string;
    /** Session locale, `de` style. */
    locale: string;
    /** `de-DE` style, what the language selector shows as selected. */
    langCountry: string;
    /** The sidebar's language selector; cached by the client. */
    languageOptions: LanguageOption[];
    /** The sidebar's country chooser, names in the viewer's language; cached by the client per language. */
    countryOptions: CountryOption[];
    /**
     * The current page under another country, `{country}` standing for the chosen code (`/{country}/meetups`); a
     * region page leads to the country-wide page, a page without a country segment carries `?country={country}`.
     */
    countrySwitchUrl: string;
    /**
     * The sidebar's timezone chooser, for a signed-in user only: the zone this request shows times in (the user's own,
     * `Europe/Berlin` without one) and `\DateTimeZone::listIdentifiers()`, cached by the client. `null` for a guest.
     */
    userTimezone: string | null;
    timezoneOptions: string[];
    /** Where "Log in" points, with the intended URL already attached. */
    loginUrl: string;
    /** The one-time note to meetup leaders (`meetup-privacy-hint-banner`); `null` once dismissed or for non-leaders. */
    meetupPrivacyHint: { dismissUrl: string } | null;
    /** The meetups the signed-in user leads, by name, for the sidebar; empty for a guest and a non-leader. */
    ledMeetups: LedMeetup[];
    /** The lines of `lang/` the frontend uses, for `useTranslator()`; cached by the client per locale. */
    translations: Translations;
};

/** A meetup the signed-in user leads (`meetup_user.is_leader`), as the old sidebar listed it under "Meetups". */
export type LedMeetup = {
    name: string;
    /** `Meetup::short_name`: the name without a leading "Einundzwanzig"; the sidebar shows it, the title the name. */
    short_name: string;
    /** The meetup's page under its own country. */
    url: string;
    /** This is the meetup's own page (not one of its dates). */
    current: boolean;
};

/** Every public page: its own props plus the SEO head. */
export type PageProps<T> = T & { seo: SeoProps };

/**
 * Laravel's length-aware paginator as `->paginate(15)` serialises it. Flux React's `<Pagination>` reads this shape
 * directly; `links` carries the numbered buttons.
 */
export type Paginated<T> = {
    data: T[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    from: number | null;
    to: number | null;
    path: string;
    first_page_url: string;
    last_page_url: string;
    prev_page_url: string | null;
    next_page_url: string | null;
    links: { url: string | null; label: string; active: boolean }[];
};

export type CountryOption = {
    /** Lowercase ISO code. */
    code: string;
    name: string;
    /** The `blade-flags` flag. */
    flag: string;
};

export type RegionOption = {
    id: number;
    /** The URL segment, `by` for Bayern. */
    code: string;
    name: string;
};

/**
 * The region listbox of the old `region.chooser`. Rendered only when `regions` is not empty; picking a region
 * navigates to `urls[code]`, clearing it to `allUrl`.
 */
export type RegionChooser = {
    regions: RegionOption[];
    selected: string | null;
    urls: Record<string, string>;
    allUrl: string;
};

export type LanguageOption = {
    /** `de-DE`. */
    value: string;
    /** `Deutsch (DE)`. */
    label: string;
    /** Where choosing it goes (`lang_country.switch`). */
    url: string;
};

/**
 * The old `<x-calendar-stream-picker>`: defaults as the visitor already chose them, the lists to change them, and
 * the feed URL the copy buttons extend with `language`, `timezone` and optionally `country`.
 */
export type CalendarStream = {
    /** `route('ics')`, with `?meetup=<id>` on a meetup's own pages. */
    baseUrl: string;
    countries: CountryOption[];
    /** Code to name, `de` to `Deutsch`, from `lang-country.languages`. */
    languages: { code: string; name: string }[];
    /** `\DateTimeZone::listIdentifiers()`. */
    timezones: string[];
    defaults: { country: string; language: string; timezone: string };
};

/** The place fields an event carries; `<OsmPlace>` decides what to show, as `<x-osm-place>` did. */
export type OsmPlace = {
    location: string | null;
    osm_type: 'node' | 'way' | 'relation' | null;
    osm_id: number | null;
    osm_name: string | null;
    osm_address: string | null;
};

/**
 * `<x-nostr-calendar-address>`: `published` with a naddr, `pending` when publishing is switched on and nothing went
 * out yet, null when publishing is off and nothing exists.
 */
export type NostrCalendarAddress =
    | {
          state: 'published';
          /** 31924 calendar (meetup) or 31923 time-based event (date). */
          kind: 31923 | 31924;
          naddr: string;
          viewers: { label: string; url: string }[];
          relays: string[];
      }
    | {
          state: 'pending';
          targetRelays: string[];
      }
    | null;

/** The contact fields of a meetup, as stored. `twitter_username` without @, `nostr` a npub. */
export type MeetupLinks = {
    telegram_link: string | null;
    webpage: string | null;
    twitter_username: string | null;
    matrix_group: string | null;
    nostr: string | null;
    simplex: string | null;
    signal: string | null;
};

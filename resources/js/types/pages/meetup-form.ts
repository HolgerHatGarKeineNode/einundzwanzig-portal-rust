import type { CityDuplicate } from '@/components/portal/city-dialog';

import type { LocalMoment, NostrCalendarAddress, PageProps } from './shared';

/** The form's fields, named as the PHP component's public properties. */
export type MeetupFormValues = {
    name: string;
    /** Edit page only (issue #167). */
    slug?: string;
    city_id: string | null;
    intro: string | null;
    telegram_link: string | null;
    webpage: string | null;
    twitter_username: string | null;
    matrix_group: string | null;
    nostr: string | null;
    simplex: string | null;
    signal: string | null;
    community: string | null;
    /** Not editable: sent back so the save sanitises it, as the PHP component did. */
    github_data: string | null;
    visible_on_map: boolean;
    rsvp_enabled: boolean;
    attendees_public: boolean;
    nostr_publishing_enabled: boolean;
};

/** What the edit page shows of the meetup besides its fields. */
export type FormMeetup = {
    id: number;
    name: string;
    /** The original upload, not a conversion. */
    logo: string | null;
    creatorName: string | null;
    createdAt: LocalMoment | null;
    updatedAt: LocalMoment | null;
    /** As if publishing were on; the page shows the pending state only while the switch is on. */
    nostrAddress: NostrCalendarAddress;
};

/** The edit page's address field (issue #167). */
export type SlugField = {
    /** The saved slug, which "Zurücksetzen" brings back. */
    current: string;
    /** The saved name's slug: "Aus dem Namen erzeugen" hides while the slug is this. */
    nameSlug: string;
    /** `url($country.'/meetup').'/'`. */
    base: string;
    /** Every earlier address, latest first; all still redirect here. */
    retired: string[];
    /** The flash of a save that changed the slug. */
    status: string | null;
    /** The live check: `?slug=` normalises and validates, `&name=` answers the name's slug. */
    check: string;
};

export type FormLeader = {
    id: number;
    name: string;
    nostr: string | null;
    avatar: string;
    isCreator: boolean;
};

export type MeetupFormProps = PageProps<{
    /** `null` on the create page. */
    meetup: FormMeetup | null;
    form: MeetupFormValues;
    cities: { id: number; label: string }[];
    countries: { id: number; name: string; flag: string }[];
    /** The city the "Stadt hinzufügen" dialog just created or picked. */
    createdCityId: number | null;
    /** A picked town whose name the country already has, waiting for a confirmation. */
    cityDuplicates: CityDuplicate[] | null;
    /** Edit page only. */
    leaders: FormLeader[] | null;
    leaderStatus: string | null;
    /** Edit page only. */
    slug: SlugField | null;
    urls: { submit: string; cities: string; leaders: string | null };
}>;

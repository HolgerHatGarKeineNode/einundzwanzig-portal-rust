import type { LocalMoment, PageProps } from '@/types/pages/shared';

/** "Meine nächsten Meetup Termine". */
export type UpcomingEvent = {
    id: number;
    url: string;
    meetup_name: string;
    logo: string | null;
    flag: string;
    country_code: string;
    city: string;
    country: string;
    start: LocalMoment;
    title: string | null;
};

/** "Meine Meetups". */
export type MyMeetup = {
    id: number;
    name: string;
    url: string;
    logo: string | null;
    is_active: boolean;
    flag: string;
    country_code: string;
    city: string;
    is_leader: boolean;
    /** Only for a leader. */
    create_event_url: string | null;
    edit_url: string | null;
};

/** An option of the "Meetup hinzufügen..." picker. */
export type AvailableMeetup = {
    id: number;
    name: string;
    logo: string | null;
    city: string;
};

export type TopCountry = {
    code: string;
    name: string;
    flag: string;
    url: string;
    user_count: number;
    /** Twelve cumulative member counts, or `[0]` without data. */
    sparkline: number[];
};

export type TopMeetup = {
    id: number;
    name: string;
    url: string;
    logo: string | null;
    is_active: boolean;
    flag: string;
    country_code: string;
    users_count: number;
    sparkline: number[];
};

export type Activity =
    | {
          type: 'meetup';
          id: number;
          name: string;
          url: string;
          logo: string | null;
          is_active: boolean;
          flag: string;
          country_code: string;
          city: string;
          country: string;
          created_at: LocalMoment | null;
      }
    | {
          type: 'event';
          id: number;
          meetup_name: string;
          url: string;
          logo: string | null;
          flag: string;
          country_code: string;
          start: LocalMoment;
          title: string | null;
          created_at: LocalMoment | null;
      };

/** `dashboard`, with the three lazy cards of the old page rendered at once. */
export type DashboardProps = PageProps<{
    upcomingEvents: UpcomingEvent[];
    myMeetups: MyMeetup[];
    availableMeetups: AvailableMeetup[];
    /** POST `selectedMeetupId` here to join; DELETE `<meetupsUrl>/<id>` to leave. */
    meetupsUrl: string;
    topCountries: TopCountry[];
    topMeetups: TopMeetup[];
    activities: Activity[];
    /** The server's clock, for relative times. */
    now: LocalMoment;
}>;

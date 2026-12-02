/**
 * Handler contract for `Courses/Index`, `Courses/Landingpage` and `Lecturers/Index`, derived from the old
 * `livewire/courses/{index,landingpage}.blade.php` and `livewire/lecturers/index.blade.php`. Conventions in
 * `./shared.ts`.
 *
 * `courses.landingpage-event` (`/{country}/course/{course}/event/{event}`) gets no page: the old route renders a
 * broken view and answers 500 for every request, valid ids included. The handler answers 500 the same way; a real
 * page is listed for P8.
 */

import type { LocalMoment, OsmPlace, PageProps, Paginated } from './shared';

export type LecturerSummary = {
    id: number;
    name: string;
    /** The `avatar` media's `thumb`; null falls back to the portal mark. */
    avatar: string | null;
};

export type CourseRow = {
    id: number;
    name: string;
    /** Full text; the list shows the first 60 characters, the name the first 30. */
    description: string | null;
    url: string;
    logo: string | null;
    lecturer: LecturerSummary | null;
    /** The next date anywhere, as the old list showed it; only the list itself is limited to the country. */
    next_event: { start: LocalMoment } | null;
    edit_url: string | null;
    create_event_url: string | null;
};

export type CoursesIndexProps = PageProps<{
    /** Courses with a date in the country, 15 per page. */
    courses: Paginated<CourseRow>;
    search: string;
    /** `courses.create`, shown to guests too as the old list did; the click leads them to the login. */
    createUrl: string;
}>;

export type CourseEventCard = OsmPlace & {
    id: number;
    from: LocalMoment;
    to: LocalMoment;
    /** City of the date, shown beside the place even when there is no place. */
    city: string | null;
    registrations: number;
    /** External sign-up page ("Details/Anmelden"). */
    link: string;
    /** `courses.events.edit`, when the viewer may update THIS date (`CourseEventPolicy`). */
    edit_url: string | null;
};

export type CoursesLandingpageProps = PageProps<{
    course: {
        id: number;
        name: string;
        /** The `logo` media's `thumb`, else the original file when there is no thumb; null without a logo. */
        logo: string | null;
        description_html: string | null;
        lecturer: {
            id: number;
            name: string;
            subtitle: string | null;
            /** `thumb` for the small avatar. */
            avatar: string | null;
            /** `preview` for the large portrait. */
            portrait: string | null;
            intro_html: string | null;
            website: string | null;
            twitter_username: string | null;
            nostr: string | null;
        } | null;
    };
    events: CourseEventCard[];
}>;

export type LecturerRow = {
    id: number;
    name: string;
    avatar: string | null;
    active: boolean;
    /** The lecturer's earliest future date over all courses. */
    next_event: {
        start: LocalMoment;
        /** The course's landing page. */
        course_url: string;
        course_name: string;
    } | null;
    /** Future dates beyond the first one ("+2 weitere Termine"). */
    more_events: number;
    courses_count: number;
    website: string | null;
    twitter_username: string | null;
    nostr: string | null;
    edit_url: string | null;
};

export type LecturersIndexProps = PageProps<{
    lecturers: Paginated<LecturerRow>;
    search: string;
    /** `lecturers.create` for a signed-in viewer. */
    createUrl: string | null;
}>;

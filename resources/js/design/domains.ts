import type { IconComponent } from '@fluxui-dev/react';
import {
    AcademicCapIcon,
    BookOpenIcon,
    BuildingOffice2Icon,
    CalendarDaysIcon,
    Cog6ToothIcon,
    ExclamationTriangleIcon,
    HomeIcon,
    IdentificationIcon,
    InboxIcon,
    LockClosedIcon,
    MapIcon,
    ServerIcon,
    ShieldCheckIcon,
    SparklesIcon,
    TagIcon,
    UserGroupIcon,
    UserIcon,
} from '@fluxui-dev/react/icons';

/**
 * Each content domain's symbol, after the old sidebar (`components/layouts/app/sidebar.blade.php`): home,
 * user-group, map, server, academic-cap, user, building-office-2, tag, shield-check, sparkles, book-open-text, cog.
 * A domain is shown by its icon, never by a colour: the portal has one accent, Bitcoin orange (DESIGN.md).
 */
export const domainIcons = {
    hero: HomeIcon,
    dashboard: HomeIcon,
    meetups: UserGroupIcon,
    meetupEvents: CalendarDaysIcon,
    map: MapIcon,
    cities: BuildingOffice2Icon,
    courses: AcademicCapIcon,
    courseEvents: CalendarDaysIcon,
    lecturers: UserIcon,
    services: ServerIcon,
    settings: Cog6ToothIcon,
    identity: IdentificationIcon,
    auth: LockClosedIcon,
    // Heroicons has no book-open-text; the plain open book is its nearest sibling.
    docs: BookOpenIcon,
    assistant: SparklesIcon,
    editorial: TagIcon,
    board: ShieldCheckIcon,
    empty: InboxIcon,
    clientError: ExclamationTriangleIcon,
    serverError: ExclamationTriangleIcon,
} satisfies Record<string, IconComponent>;

export type Domain = keyof typeof domainIcons;

import { Button, Dropdown, Header, Main, Sidebar } from '@fluxui-dev/react';
import {
    AcademicCapIcon,
    ArrowRightEndOnRectangleIcon,
    ArrowRightStartOnRectangleIcon,
    Bars2Icon,
    BookOpenIcon,
    BuildingOffice2Icon,
    CheckIcon,
    ClipboardDocumentIcon,
    CodeBracketIcon,
    Cog6ToothIcon,
    HomeIcon,
    MapIcon,
    MegaphoneIcon,
    ServerIcon,
    ShieldCheckIcon,
    SparklesIcon,
    StarIcon,
    TagIcon,
    UserGroupIcon,
    UserIcon,
} from '@fluxui-dev/react/icons';
import { Link, router, usePage } from '@inertiajs/react';
import { Fragment, type ReactNode } from 'react';

import { Callout } from '@/components/portal/callout';
import { CountryChooser } from '@/components/portal/country-chooser';
import { FlashToast } from '@/components/portal/flash-toast';
import { LanguageSelect } from '@/components/portal/language-select';
import { TimezoneChooser } from '@/components/portal/timezone-chooser';
import { Wordmark } from '@/components/wordmark';
import { AppearanceSwitch } from '@/components/appearance-switch';
import { copyToClipboard } from '@/lib/clipboard';
import { useShared } from '@/lib/shared';
import { type Translate, useTranslator } from '@/lib/translation';
import type { LedMeetup } from '@/types/pages/shared';

type ShellUser = { name: string; avatar?: string | null; npub?: string | null; shortNpub?: string | null };

type AppShellProps = {
    children: ReactNode;
    /** Country code of the current view; every country-scoped link carries it, as in the old portal. */
    country?: string;
    user?: ShellUser | null;
};

/** The path segment that names a section, most specific first; `map-world` before `map`, `meetup` covers events. */
const sections = (t: Translate): [segment: string, name: string][] => [
    ['all-meetups', t('Alle Meetups')],
    ['map-world', t('Welt-Karte')],
    ['map', t('Karte')],
    ['meetups', t('Meetups')],
    ['meetup', t('Meetups')],
    ['services', t('Self Hosted Services')],
    ['service', t('Self Hosted Services')],
    ['courses', t('Kurse')],
    ['course', t('Kurse')],
    ['lecturers', t('Dozenten')],
    ['lecturer', t('Dozenten')],
    ['cities', t('Städte/Gebiete')],
    ['city', t('Städte/Gebiete')],
    ['dashboard', t('Dashboard')],
    ['settings', t('Settings')],
    ['ki-assistent', t('KI-Assistent')],
    ['docs', t('API Dokumentation')],
    ['kaninchenbau', t('Bitcoin - Rabbit Hole')],
    ['tags', t('Tags verwalten')],
    ['admin', t('Webhook-Freigaben')],
];

/**
 * The mobile header names the section the page belongs to, the same label its sidebar link carries. Form routes are
 * `meetup-create`, `city-edit/…`: the suffix is dropped, so a form names its section instead of the brand.
 */
function sectionOf(url: string, t: Translate) {
    const segments = url
        .split(/[?#]/)[0]
        .split('/')
        .map((segment) => segment.replace(/-(create|edit)$/, ''));
    return sections(t).find(([segment]) => segments.includes(segment));
}

function sectionName(url: string, t: Translate) {
    return sectionOf(url, t)?.[1] ?? t('EINUNDZWANZIG');
}

/** A record's page belongs to its list: `meetup/…` lights "Meetups", `city/…` "Städte/Gebiete". */
const listOf: Record<string, string> = {
    meetup: 'meetups',
    service: 'services',
    course: 'courses',
    lecturer: 'lecturers',
    city: 'cities',
};

/**
 * The section whose item the URL lights. On the page of a meetup the user leads, that meetup's own item is current
 * instead, as in the old sidebar, where the list items lit only on the lists: one current item, not two.
 */
export function currentSection(url: string, ledMeetups: LedMeetup[]): string | null {
    if (ledMeetups.some((meetup) => meetup.current)) return null;
    const segment = sectionOf(url, (key) => key)?.[0];
    return segment ? (listOf[segment] ?? segment) : null;
}

/**
 * The signed-in and public app frame, after the old `components/layouts/app/sidebar.blade.php`: a sidebar that is
 * the mobile navigation as well (off-canvas below 1024 px), a header with the toggle, the mark and the section name
 * below that width, and Main.
 * Each item leads with the old sidebar's icon for its section (home, user-group, map, server, academic-cap, …);
 * the item of the section the URL belongs to is current, a record's page included. The country and language choosers,
 * and for a signed-in user the timezone chooser, close the sidebar's scrolling part, and the country chooser sits in
 * the mobile header as well, as in the old frame.
 * A guest finds "Log in" where a member's account menu sits, and as an icon in the mobile header; the old frame
 * offered guests no login in its sidebar at all.
 */
export function AppShell({ children, country = 'de', user = null }: AppShellProps) {
    const { t } = useTranslator();
    // The country is the URL segment as typed; encoded, a crafted one such as `\evil.com` stays a path.
    const c = `/${encodeURIComponent(country)}`;
    const { url } = usePage();
    const shared = useShared();
    const can = shared.auth.can;
    const current = currentSection(url, shared.ledMeetups);
    const npub = user?.npub;
    const countryUrl = (code: string) =>
        shared.countrySwitchUrl ? shared.countrySwitchUrl.replace('{country}', encodeURIComponent(code)) : undefined;

    return (
        <div className="app-canvas min-h-dvh">
            <Sidebar
                sticky
                collapsible="mobile"
                breakpoint={1024}
                role="region"
                aria-label={t('Sidebar')}
                className="w-72 border-e border-line bg-(--color-sidebar) lg:h-dvh"
            >
                <Sidebar.Header>
                    <Sidebar.Brand
                        href="/welcome"
                        name={t('EINUNDZWANZIG Portal')}
                        logo={<Wordmark className="size-10" />}
                        logoClassName="h-10 min-w-10 rounded-none"
                    />
                    <Sidebar.Collapse className="lg:hidden" tooltip={t('Menü schließen')} />
                </Sidebar.Header>

                {/* Only the nav scrolls; the account row below stays in view on a short screen. */}
                <div className="-mx-4 flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain px-4">
                    <Sidebar.Nav aria-label={t('Hauptnavigation')}>
                        <Sidebar.Group className={groupGap} heading={<GroupHeading>{t('App')}</GroupHeading>}>
                            <NavItem icon={HomeIcon} href={`${c}/dashboard`} current={current === 'dashboard'}>
                                {t('Dashboard')}
                            </NavItem>
                        </Sidebar.Group>
                        <Sidebar.Group className={groupGap} heading={<GroupHeading>{t('Meetups')}</GroupHeading>}>
                            <NavItem icon={UserGroupIcon} href={`${c}/meetups`} current={current === 'meetups'}>
                                {t('Meetups')}
                            </NavItem>
                            <NavItem icon={UserGroupIcon} href={`${c}/all-meetups`} current={current === 'all-meetups'}>
                                {t('Alle Meetups')}
                            </NavItem>
                            <NavItem icon={MapIcon} href={`${c}/map`} current={current === 'map'}>
                                {t('Karte')}
                            </NavItem>
                            <NavItem icon={MapIcon} href={`${c}/map-world`} current={current === 'map-world'}>
                                {t('Welt-Karte')}
                            </NavItem>
                            {/* The meetups the user leads (issue #45): the short name, cut with an ellipsis, the full
                                name in the title. */}
                            {shared.ledMeetups.map((meetup) => (
                                <NavItem
                                    key={meetup.url}
                                    icon={StarIcon}
                                    href={meetup.url}
                                    current={meetup.current}
                                    title={meetup.name}
                                    data-testid="sidebar-my-meetup"
                                >
                                    {meetup.short_name}
                                </NavItem>
                            ))}
                        </Sidebar.Group>
                        <Sidebar.Group
                            className={groupGap}
                            heading={<GroupHeading>{t('Community & Dienste')}</GroupHeading>}
                        >
                            <NavItem icon={ServerIcon} href={`${c}/services`} current={current === 'services'}>
                                {t('Self Hosted Services')}
                            </NavItem>
                        </Sidebar.Group>
                        <Sidebar.Group className={groupGap} heading={<GroupHeading>{t('Kurse')}</GroupHeading>}>
                            <NavItem icon={AcademicCapIcon} href={`${c}/courses`} current={current === 'courses'}>
                                {t('Kurse')}
                            </NavItem>
                            <NavItem icon={UserIcon} href={`${c}/lecturers`} current={current === 'lecturers'}>
                                {t('Dozenten')}
                            </NavItem>
                        </Sidebar.Group>
                        <Sidebar.Group className={groupGap} heading={<GroupHeading>{t('Diverses')}</GroupHeading>}>
                            <NavItem icon={BuildingOffice2Icon} href={`${c}/cities`} current={current === 'cities'}>
                                {t('Städte/Gebiete')}
                            </NavItem>
                        </Sidebar.Group>
                        {/* Findability only: each page checks the same gate itself. */}
                        {can?.moderateTags ? (
                            <Sidebar.Group className={groupGap} heading={<GroupHeading>{t('Redaktion')}</GroupHeading>}>
                                <NavItem
                                    icon={TagIcon}
                                    href={`${c}/tags/moderation`}
                                    current={current === 'tags'}
                                    data-testid="sidebar-tags-moderation"
                                >
                                    {t('Tags verwalten')}
                                </NavItem>
                            </Sidebar.Group>
                        ) : null}
                        {can?.reviewWebhooks ? (
                            <Sidebar.Group className={groupGap} heading={<GroupHeading>{t('Vorstand')}</GroupHeading>}>
                                <NavItem
                                    icon={ShieldCheckIcon}
                                    href={`${c}/admin/webhooks`}
                                    current={current === 'admin'}
                                    data-testid="sidebar-admin-webhooks"
                                >
                                    {t('Webhook-Freigaben')}
                                </NavItem>
                            </Sidebar.Group>
                        ) : null}
                    </Sidebar.Nav>

                    <div aria-hidden className="mx-3 my-2 border-t border-line" />

                    <Sidebar.Nav aria-label={t('Weitere')}>
                        <NavItem icon={SparklesIcon} href="/ki-assistent" current={current === 'ki-assistent'} newTab>
                            {t('KI-Assistent')}
                        </NavItem>
                        <NavItem icon={BookOpenIcon} href="/docs/api" current={current === 'docs'} newTab>
                            {t('API Dokumentation')}
                        </NavItem>
                        <NavItem
                            icon={CodeBracketIcon}
                            href="https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal-rust"
                            current={false}
                            newTab
                        >
                            {t('Repository')}
                        </NavItem>
                    </Sidebar.Nav>

                    <div aria-hidden className="mx-3 my-2 border-t border-line" />

                    {/* The old sidebar's "Land auswählen", "Sprache wechseln" and, signed in only, "Zeitzone", each
                        heading the control's label. */}
                    <div className="flex flex-col gap-4 px-3 pt-2 pb-4">
                        <CountryChooser
                            label={t('Land auswählen')}
                            countries={shared.countryOptions}
                            value={country}
                            urlOf={countryUrl}
                        />
                        <LanguageSelect label={t('Sprache wechseln')} languages={shared.languageOptions} />
                        {shared.userTimezone ? (
                            <TimezoneChooser
                                label={t('Zeitzone')}
                                timezones={shared.timezoneOptions}
                                value={shared.userTimezone}
                                url={`${c}/settings/timezone`}
                            />
                        ) : null}
                    </div>
                </div>

                <div className="-mx-4 flex shrink-0 flex-col gap-3 border-t border-line px-4 pt-4">
                    <AppearanceSwitch />

                    {user ? (
                        <Dropdown position="top" align="start">
                            <Dropdown.Trigger>
                                <Sidebar.Profile name={user.name} avatar={user.avatar ?? undefined} />
                            </Dropdown.Trigger>
                            <Dropdown.Menu>
                                {npub ? (
                                    <>
                                        <Dropdown.Heading className="font-mono" data-testid="user-menu-npub">
                                            {user.shortNpub}
                                        </Dropdown.Heading>
                                        <Dropdown.Item
                                            icon={ClipboardDocumentIcon}
                                            onClick={() => copyToClipboard(npub, t)}
                                            data-testid="user-menu-copy-npub"
                                        >
                                            {t('npub kopieren')}
                                        </Dropdown.Item>
                                    </>
                                ) : null}
                                <Dropdown.Item icon={Cog6ToothIcon} href={`${c}/settings/profile`}>
                                    {t('Settings')}
                                </Dropdown.Item>
                                <Dropdown.Separator />
                                <Dropdown.Item
                                    icon={ArrowRightStartOnRectangleIcon}
                                    render={<Link href="/logout" method="post" />}
                                >
                                    {t('Log Out')}
                                </Dropdown.Item>
                            </Dropdown.Menu>
                        </Dropdown>
                    ) : (
                        <Button
                            variant="primary"
                            icon={ArrowRightEndOnRectangleIcon}
                            render={<Link href={shared.loginUrl} />}
                            className="w-full"
                        >
                            {t('Log in')}
                        </Button>
                    )}
                </div>
            </Sidebar>

            {/* 16px sides and 4px between the controls, so 320px keeps two lines' room for the section name; every
                control is 44px square. */}
            <Header className="gap-1 border-b border-line bg-(--color-sidebar) px-4 lg:hidden">
                <Sidebar.Toggle
                    icon={Bars2Icon}
                    inset="left"
                    aria-label={t('Menü öffnen')}
                    data-test="sidebar-open"
                    className="size-11"
                />
                <Link href="/welcome" className="flex min-h-11 min-w-0 items-center gap-2 rounded-md">
                    <Wordmark className="size-8 shrink-0" />
                    <span className="sr-only">{t('EINUNDZWANZIG Portal')}, </span>
                    <SectionTitle name={sectionName(url, t)} />
                </Link>
                {/* The old mobile header's quick country chooser, as flag and code; the sidebar keeps the field. */}
                <CountryChooser
                    compact
                    aria-label={t('Land auswählen')}
                    countries={shared.countryOptions}
                    value={country}
                    urlOf={countryUrl}
                    className="ms-auto shrink-0"
                />
                {user ? null : (
                    <Button
                        variant="ghost"
                        icon={ArrowRightEndOnRectangleIcon}
                        render={<Link href={shared.loginUrl} />}
                        aria-label={t('Log in')}
                        className="-me-2.5 size-11 shrink-0"
                    />
                )}
            </Header>

            {/* Here rather than on a page: the sidebar's timezone chooser saves from any of them. */}
            <FlashToast />

            <Main>
                <main className="flex flex-col gap-8">
                    {shared.meetupPrivacyHint ? <PrivacyHint dismissUrl={shared.meetupPrivacyHint.dismissUrl} /> : null}
                    {children}
                </main>
            </Main>
        </div>
    );
}

/**
 * The section name in the mobile header: up to two lines rather than an ellipsis, so "Self Hosted Services" stays
 * whole at 320px; a slash is a break point, which "Städte/Gebiete" needs there.
 */
function SectionTitle({ name }: { name: string }) {
    return (
        <span className="line-clamp-2 leading-tight font-semibold text-ink">
            {name.split('/').map((part, index) => (
                <Fragment key={index}>
                    {index > 0 ? (
                        <>
                            /<wbr />
                        </>
                    ) : null}
                    {part}
                </Fragment>
            ))}
        </span>
    );
}

/**
 * Group headings sit a step below the items: 13px semibold in the tertiary role (ink-subtle, 5.10:1 light, 6.18:1
 * dark), where Flux paints zinc-400 (3.05:1). Each group opens 24px under the last item and its heading stands 4px
 * above its first.
 */
function GroupHeading({ children }: { children: ReactNode }) {
    return <span className="text-xs font-semibold text-ink-subtle">{children}</span>;
}

const groupGap = 'mt-4 first:mt-0 [&>div:first-child]:pt-2 [&>div:first-child]:pb-1';

type NavItemProps = {
    icon: typeof HomeIcon;
    href: string;
    current: boolean;
    children: ReactNode;
    /** Opens in a new tab as a plain `<a>`; `/docs/api` is not an Inertia page, so a router visit showed it in a blank modal. */
    newTab?: boolean;
    title?: string;
    'data-testid'?: string;
};

/**
 * A sidebar link: the section's icon as a 20px outline, filled only on the current item, and the label in muted ink
 * (7.57:1, AAA) in both modes. `current` comes from the section of the URL, so a record's page lights its list.
 */
function NavItem({ icon: Icon, href, current, children, newTab, ...data }: NavItemProps) {
    return (
        <Sidebar.Item
            {...data}
            href={href}
            {...(newTab ? { target: '_blank', rel: 'noopener noreferrer' } : {})}
            current={current}
            icon={<Icon variant={current ? 'solid' : 'outline'} aria-hidden className="size-5 shrink-0" />}
            className="text-ink-muted dark:text-ink-muted"
        >
            {children}
        </Sidebar.Item>
    );
}

/** `meetup-privacy-hint-banner`: shown above every page until the leader dismisses it once. */
function PrivacyHint({ dismissUrl }: { dismissUrl: string }) {
    const { t } = useTranslator();
    return (
        <Callout
            variant="secondary"
            icon={MegaphoneIcon}
            data-testid="meetup-privacy-hint"
            actions={
                <Button
                    variant="primary"
                    size="sm"
                    icon={CheckIcon}
                    onClick={() => router.delete(dismissUrl, { preserveScroll: true })}
                >
                    {t('Verstanden')}
                </Button>
            }
        >
            <Callout.Heading>{t('Neu: Anmeldung & Sichtbarkeit pro Meetup')}</Callout.Heading>
            <Callout.Text>
                {t(
                    'Du kannst jetzt pro Meetup steuern, ob sich Besucher anmelden können und ob die Teilnehmerliste öffentlich sichtbar ist. Öffne dein Meetup zum Bearbeiten und findest die neue Sektion „Anmeldung & Sichtbarkeit“.',
                )}
            </Callout.Text>
        </Callout>
    );
}

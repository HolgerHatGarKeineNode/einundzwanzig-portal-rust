import { Button, Dropdown, Header, Main, Sidebar, Spacer } from '@fluxui-dev/react';
import {
    ArrowRightStartOnRectangleIcon,
    Bars2Icon,
    CheckIcon,
    ClipboardDocumentIcon,
    CodeBracketIcon,
    Cog6ToothIcon,
    GlobeEuropeAfricaIcon,
    MegaphoneIcon,
} from '@fluxui-dev/react/icons';
import { Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Callout } from '@/components/portal/callout';
import { AppMark } from '@/components/app-mark';
import { AppearanceSwitch } from '@/components/appearance-switch';
import { Plate } from '@/components/plate';
import type { Domain } from '@/design/plates';
import { copyToClipboard } from '@/lib/clipboard';
import { useShared } from '@/lib/shared';
import { type Translate, useTranslator } from '@/lib/translation';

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
function sectionName(url: string, t: Translate) {
    const segments = url
        .split(/[?#]/)[0]
        .split('/')
        .map((segment) => segment.replace(/-(create|edit)$/, ''));
    return sections(t).find(([segment]) => segments.includes(segment))?.[1] ?? t('EINUNDZWANZIG');
}

/**
 * The signed-in and public app frame, after the old `components/layouts/app/sidebar.blade.php`: a sidebar that is
 * the mobile navigation as well (off-canvas below 1024 px), a header with the toggle, the mark and the section name
 * below that width, and Main.
 * Each item leads with its domain's plate, so the colour a page header shows is the colour its link wears.
 */
export function AppShell({ children, country = 'de', user = null }: AppShellProps) {
    const { t } = useTranslator();
    // The country is the URL segment as typed; encoded, a crafted one such as `\evil.com` stays a path.
    const c = `/${encodeURIComponent(country)}`;
    const { url } = usePage();
    const shared = useShared();
    const can = shared.auth.can;
    const npub = user?.npub;

    return (
        <div className="app-canvas min-h-dvh">
            <Sidebar
                sticky
                collapsible="mobile"
                breakpoint={1024}
                role="region"
                aria-label={t('Sidebar')}
                className="w-72 border-e border-line bg-(--color-sidebar)"
            >
                <Sidebar.Header>
                    <Sidebar.Brand href="/welcome" name={t('EINUNDZWANZIG Portal')} logo={<AppMark />} />
                    <Sidebar.Collapse className="lg:hidden" tooltip={t('Menü schließen')} />
                </Sidebar.Header>

                <Sidebar.Nav aria-label={t('Hauptnavigation')}>
                    <Sidebar.Group heading={<GroupHeading>{t('App')}</GroupHeading>}>
                        <Sidebar.Item icon={<NavPlate domain="dashboard" />} href={`${c}/dashboard`}>
                            {t('Dashboard')}
                        </Sidebar.Item>
                    </Sidebar.Group>
                    <Sidebar.Group heading={<GroupHeading>{t('Meetups')}</GroupHeading>}>
                        <Sidebar.Item icon={<NavPlate domain="meetups" />} href={`${c}/meetups`}>
                            {t('Meetups')}
                        </Sidebar.Item>
                        <Sidebar.Item
                            icon={<NavPlate domain="meetups" />}
                            iconTrailing={GlobeEuropeAfricaIcon}
                            href={`${c}/all-meetups`}
                        >
                            {t('Alle Meetups')}
                        </Sidebar.Item>
                        <Sidebar.Item icon={<NavPlate domain="map" />} href={`${c}/map`}>
                            {t('Karte')}
                        </Sidebar.Item>
                        <Sidebar.Item
                            icon={<NavPlate domain="map" />}
                            iconTrailing={GlobeEuropeAfricaIcon}
                            href={`${c}/map-world`}
                        >
                            {t('Welt-Karte')}
                        </Sidebar.Item>
                    </Sidebar.Group>
                    <Sidebar.Group heading={<GroupHeading>{t('Community & Dienste')}</GroupHeading>}>
                        <Sidebar.Item icon={<NavPlate domain="services" />} href={`${c}/services`}>
                            {t('Self Hosted Services')}
                        </Sidebar.Item>
                    </Sidebar.Group>
                    <Sidebar.Group heading={<GroupHeading>{t('Kurse')}</GroupHeading>}>
                        <Sidebar.Item icon={<NavPlate domain="courses" />} href={`${c}/courses`}>
                            {t('Kurse')}
                        </Sidebar.Item>
                        <Sidebar.Item icon={<NavPlate domain="lecturers" />} href={`${c}/lecturers`}>
                            {t('Dozenten')}
                        </Sidebar.Item>
                    </Sidebar.Group>
                    <Sidebar.Group heading={<GroupHeading>{t('Diverses')}</GroupHeading>}>
                        <Sidebar.Item icon={<NavPlate domain="cities" />} href={`${c}/cities`}>
                            {t('Städte/Gebiete')}
                        </Sidebar.Item>
                    </Sidebar.Group>
                    {/* Findability only: each page checks the same gate itself. */}
                    {can?.moderateTags ? (
                        <Sidebar.Group heading={<GroupHeading>{t('Redaktion')}</GroupHeading>}>
                            <Sidebar.Item
                                icon={<NavPlate domain="editorial" />}
                                href={`${c}/tags/moderation`}
                                data-testid="sidebar-tags-moderation"
                            >
                                {t('Tags verwalten')}
                            </Sidebar.Item>
                        </Sidebar.Group>
                    ) : null}
                    {can?.reviewWebhooks ? (
                        <Sidebar.Group heading={<GroupHeading>{t('Vorstand')}</GroupHeading>}>
                            <Sidebar.Item
                                icon={<NavPlate domain="board" />}
                                href={`${c}/admin/webhooks`}
                                data-testid="sidebar-admin-webhooks"
                            >
                                {t('Webhook-Freigaben')}
                            </Sidebar.Item>
                        </Sidebar.Group>
                    ) : null}
                </Sidebar.Nav>

                <div aria-hidden className="mx-3 my-2 border-t border-line" />

                <Sidebar.Nav aria-label={t('Weitere')}>
                    <Sidebar.Item icon={<NavPlate domain="assistant" />} href="/ki-assistent">
                        {t('KI-Assistent')}
                    </Sidebar.Item>
                    <Sidebar.Item icon={<NavPlate domain="docs" />} href="/docs/api">
                        {t('API Dokumentation')}
                    </Sidebar.Item>
                    <Sidebar.Item
                        icon={CodeBracketIcon}
                        href="https://github.com/HolgerHatGarKeineNode/einundzwanzig-app"
                    >
                        {t('Repository')}
                    </Sidebar.Item>
                </Sidebar.Nav>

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
                ) : null}
            </Sidebar>

            <Header className="border-b border-line bg-(--color-sidebar) lg:hidden">
                <Sidebar.Toggle icon={Bars2Icon} inset="left" aria-label={t('Menü öffnen')} data-test="sidebar-open" />
                <Link href="/welcome" className="ms-1 flex min-w-0 items-center gap-3 rounded-md">
                    <AppMark />
                    <span className="sr-only">{t('EINUNDZWANZIG Portal')}, </span>
                    <span className="truncate font-semibold text-ink">{sectionName(url, t)}</span>
                </Link>
                <Spacer />
            </Header>

            <Main>
                <main className="flex flex-col gap-8">
                    {shared.meetupPrivacyHint ? <PrivacyHint dismissUrl={shared.meetupPrivacyHint.dismissUrl} /> : null}
                    {children}
                </main>
            </Main>
        </div>
    );
}

/** Flux paints group headings zinc-400, 3.05:1 on white; the muted ink role reaches 7.59:1 and 13:1 in dark. */
function GroupHeading({ children }: { children: ReactNode }) {
    return <span className="text-ink-muted">{children}</span>;
}

/** The domain's colour as the item's icon: the colour a page's title band shows is the colour its link wears. */
function NavPlate({ domain }: { domain: Domain }) {
    return <Plate domain={domain} className="size-5 shrink-0 rounded-md" />;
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

import { Avatar, Button, Heading, Text } from '@fluxui-dev/react';
import { BoltIcon, ClockIcon, GlobeAltIcon, MapPinIcon, PencilIcon, XMarkIcon } from '@fluxui-dev/react/icons';

import { DateChip } from '@/components/portal/date-chip';
import { EmptyState } from '@/components/portal/empty-state';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { EventCard, eventGrid } from '@/components/portal/event-card';
import { IdentityBand } from '@/components/portal/identity-band';
import { OsmPlace } from '@/components/portal/osm-place';
import { detailAside, detailGrid, Section } from '@/components/portal/section';
import { PublicPage } from '@/layouts/public-page';
import { asDate, asTime } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import type { CourseEventCard as CourseEvent, CoursesLandingpageProps } from '@/types/pages/courses';

/**
 * `courses.landingpage`. The dates are a full-width row above the description, as on the meetup page: someone
 * arriving here wants to know when and where first, and the old page put that below two screens of text. A full row
 * fits three or four date cards without an empty grid cell. Below it, the description (72ch) sits beside a sticky
 * lecturer column.
 */
export default function CoursesLandingpage({ seo, course, events }: CoursesLandingpageProps) {
    const { t } = useTranslator();
    const lecturer = course.lecturer;

    return (
        <PublicPage seo={seo}>
            <IdentityBand
                domain="courses"
                avatar={<EntityAvatar src={course.logo} domain="courses" className="size-24" />}
                title={course.name}
                subtitle={
                    lecturer ? (
                        <span className="flex items-center gap-2">
                            <Avatar size="xs" circle name={lecturer.name} src={lecturer.avatar ?? undefined} alt="" />
                            {lecturer.name}
                        </span>
                    ) : null
                }
            />

            <Section title={t('Kommende Veranstaltungen')}>
                {events.length > 0 ? (
                    <ul className={eventGrid}>
                        {events.map((event) => (
                            <li key={event.id} className="flex">
                                <CourseEventCard event={event} />
                            </li>
                        ))}
                    </ul>
                ) : (
                    <EmptyState>
                        <p className="font-semibold">{t('Keine bevorstehenden Termine')}</p>
                        <p className="text-ink-muted">{t('As soon as a new date is set, it appears here.')}</p>
                    </EmptyState>
                )}
            </Section>

            {course.description_html || lecturer ? (
                <div className={detailGrid}>
                    {course.description_html ? (
                        <Section title={t('Über den Kurs')} className="min-w-0">
                            <div
                                className="prose max-w-[72ch]"
                                dangerouslySetInnerHTML={{ __html: course.description_html }}
                            />
                        </Section>
                    ) : null}

                    {lecturer ? (
                        <aside className={detailAside}>
                            <section
                                aria-labelledby="lecturer-heading"
                                className="flex flex-col gap-4 rounded-plate border border-line bg-surface-raised p-6"
                            >
                                <p className="text-sm font-semibold text-ink-muted">{t('Über den Dozenten')}</p>
                                <div className="flex items-center gap-4">
                                    <EntityAvatar
                                        src={lecturer.portrait ?? lecturer.avatar}
                                        domain="lecturers"
                                        className="size-24 rounded-2xl"
                                    />
                                    <div className="flex min-w-0 flex-col gap-1">
                                        <Heading
                                            level={2}
                                            size="lg"
                                            id="lecturer-heading"
                                            className="text-xl font-bold wrap-anywhere"
                                        >
                                            {lecturer.name}
                                        </Heading>
                                        {lecturer.subtitle ? (
                                            <Text className="text-ink-muted">{lecturer.subtitle}</Text>
                                        ) : null}
                                    </div>
                                </div>
                                {lecturer.intro_html ? (
                                    <div
                                        className="prose text-sm"
                                        dangerouslySetInnerHTML={{ __html: lecturer.intro_html }}
                                    />
                                ) : null}
                                <LecturerLinks lecturer={lecturer} />
                            </section>
                            <CourseFacts events={events} />
                        </aside>
                    ) : null}
                </div>
            ) : null}
        </PublicPage>
    );
}

function CourseEventCard({ event }: { event: CourseEvent }) {
    const { t, tChoice } = useTranslator();
    return (
        <EventCard
            domain="courseEvents"
            start={event.from}
            title={asDate(event.from)}
            actions={
                <>
                    <Button
                        href={event.link}
                        target="_blank"
                        rel="noopener noreferrer"
                        variant="primary"
                        className="flex-1"
                    >
                        {t('Details/Anmelden')}
                    </Button>
                    {event.edit_url ? (
                        <Button href={event.edit_url} variant="ghost" icon={PencilIcon}>
                            {t('Bearbeiten')}
                        </Button>
                    ) : null}
                </>
            }
        >
            <p className="flex items-center gap-2 font-semibold tabular-nums">
                <ClockIcon variant="micro" className="size-4 shrink-0 text-ink-muted" aria-hidden />
                {t(':from - :to Uhr', { from: asTime(event.from), to: asTime(event.to) })}
            </p>
            {event.osm_name || event.location || event.city ? (
                <div className="flex items-start gap-2">
                    <MapPinIcon variant="micro" className="mt-1 size-4 shrink-0 text-ink-muted" aria-hidden />
                    <div className="min-w-0 wrap-anywhere">
                        <OsmPlace place={event} />
                        {event.city ? <p className="text-sm text-ink-muted">{event.city}</p> : null}
                    </div>
                </div>
            ) : null}
            <p className="mt-auto text-sm text-ink-muted tabular-nums">
                {tChoice(':count Anmeldung|:count Anmeldungen', event.registrations)}
            </p>
        </EventCard>
    );
}

function LecturerLinks({ lecturer }: { lecturer: NonNullable<CoursesLandingpageProps['course']['lecturer']> }) {
    const { t } = useTranslator();
    const links = [
        lecturer.website ? { href: lecturer.website, label: t('Website'), icon: GlobeAltIcon } : null,
        lecturer.twitter_username
            ? { href: `https://twitter.com/${lecturer.twitter_username}`, label: t('Twitter'), icon: XMarkIcon }
            : null,
        lecturer.nostr ? { href: `https://njump.me/${lecturer.nostr}`, label: t('Nostr'), icon: BoltIcon } : null,
    ].filter((link) => link !== null);

    if (links.length === 0) return null;

    return (
        <div className="flex flex-wrap gap-2 pt-2">
            {links.map(({ href, label, icon }) => (
                <Button
                    key={label}
                    href={href}
                    target="_blank"
                    rel="noopener noreferrer"
                    variant="ghost"
                    size="sm"
                    icon={icon}
                >
                    {label}
                </Button>
            ))}
        </div>
    );
}

/** The next date and the count, so the side column answers "when?" while the reader scrolls the description. */
function CourseFacts({ events }: { events: CourseEvent[] }) {
    const { t, tChoice } = useTranslator();
    const next = events[0];
    if (!next) return null;

    return (
        <section
            aria-label={t('Dates at a glance')}
            className="flex flex-col gap-3 rounded-plate border border-line bg-surface-raised p-6"
        >
            <p className="text-sm font-semibold text-ink-muted">{t('Nächster Termin')}</p>
            <DateChip domain="courseEvents">{`${asDate(next.from)} ${asTime(next.from)}`}</DateChip>
            {next.city ? <p className="text-sm text-ink-muted">{next.city}</p> : null}
            <p className="text-sm text-ink-muted tabular-nums">
                {tChoice(':count date planned|:count dates planned', events.length)}
            </p>
        </section>
    );
}

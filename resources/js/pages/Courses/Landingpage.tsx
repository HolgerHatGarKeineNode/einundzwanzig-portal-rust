import { Avatar, Button, Heading, Text } from '@fluxui-dev/react';
import { BoltIcon, ClockIcon, GlobeAltIcon, MapPinIcon, PencilIcon, XMarkIcon } from '@fluxui-dev/react/icons';

import { EntityAvatar } from '@/components/portal/entity-avatar';
import { IdentityBand } from '@/components/portal/identity-band';
import { OsmPlace } from '@/components/portal/osm-place';
import { Section } from '@/components/portal/section';
import { plateClass, plates } from '@/design/plates';
import { PublicPage } from '@/layouts/public-page';
import { cx } from '@/lib/cx';
import { asDate, asTime, choice } from '@/lib/format';
import type { CourseEventCard, CoursesLandingpageProps } from '@/types/pages/courses';

/**
 * `courses.landingpage`. The dates move above the description, as on the meetup page: someone arriving here wants
 * to know when and where first, and the old page put that below two screens of text.
 */
export default function CoursesLandingpage({ seo, course, events }: CoursesLandingpageProps) {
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

            {events.length > 0 ? (
                <Section title="Kommende Veranstaltungen">
                    <ul className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                        {events.map((event) => (
                            <li key={event.id} className="flex">
                                <EventCard event={event} />
                            </li>
                        ))}
                    </ul>
                </Section>
            ) : null}

            <div className="grid gap-8 lg:grid-cols-12">
                <div className="flex min-w-0 flex-col gap-8 lg:col-span-8">
                    {course.description_html ? (
                        <Section title="Über den Kurs">
                            <div className="prose" dangerouslySetInnerHTML={{ __html: course.description_html }} />
                        </Section>
                    ) : null}

                    {lecturer ? (
                        <Section title="Über den Dozenten">
                            <div className="flex flex-col gap-4 rounded-plate border border-line bg-surface-raised p-4 sm:flex-row sm:p-6">
                                <EntityAvatar
                                    src={lecturer.avatar}
                                    domain="lecturers"
                                    className="size-16 rounded-full"
                                />
                                <div className="flex min-w-0 flex-1 flex-col gap-2">
                                    <Heading level={3} size="lg" className="text-lg font-semibold">
                                        {lecturer.name}
                                    </Heading>
                                    {lecturer.subtitle ? (
                                        <Text className="text-ink-muted">{lecturer.subtitle}</Text>
                                    ) : null}
                                    {lecturer.intro_html ? (
                                        <div
                                            className="prose"
                                            dangerouslySetInnerHTML={{ __html: lecturer.intro_html }}
                                        />
                                    ) : null}
                                    <LecturerLinks lecturer={lecturer} />
                                </div>
                            </div>
                        </Section>
                    ) : null}
                </div>

                {lecturer?.portrait ? (
                    <aside className="min-w-0 lg:col-span-4">
                        <div className="flex flex-col gap-4 lg:sticky lg:top-8">
                            <Heading level={2} size="lg" className="text-lg font-semibold">
                                Dozent
                            </Heading>
                            <div
                                className={cx(
                                    'plate rounded-plate p-2 shadow-plate',
                                    plateClass[plates.lecturers.plate],
                                )}
                            >
                                <img src={lecturer.portrait} alt={lecturer.name} className="w-full rounded-lg" />
                            </div>
                        </div>
                    </aside>
                ) : null}
            </div>
        </PublicPage>
    );
}

function EventCard({ event }: { event: CourseEventCard }) {
    return (
        <article className="plate-live flex w-full flex-col overflow-hidden rounded-plate border border-line bg-surface-raised shadow-plate">
            <div className={cx('plate plate-across p-2 [--tx-size:8px]', plateClass[plates.courseEvents.plate])}>
                <div className="plate-scrim px-3 py-2">
                    <Heading level={3} size="lg" className="font-mono text-xl font-bold tabular-nums">
                        {asDate(event.from)}
                    </Heading>
                </div>
            </div>
            <div className="flex flex-1 flex-col gap-3 p-4">
                <p className="flex items-center gap-2 font-mono font-semibold tabular-nums">
                    <ClockIcon variant="micro" className="size-4 shrink-0" aria-hidden />
                    {`${asTime(event.from)} - ${asTime(event.to)} Uhr`}
                </p>
                {event.osm_name || event.location || event.city ? (
                    <div className="flex items-start gap-2">
                        <MapPinIcon variant="micro" className="mt-1 size-4 shrink-0" aria-hidden />
                        <div className="min-w-0 wrap-anywhere">
                            <OsmPlace place={event} />
                            {event.city ? <p className="text-sm text-ink-muted">{event.city}</p> : null}
                        </div>
                    </div>
                ) : null}
                <p className="text-sm text-ink-muted">
                    {choice(event.registrations, ':count Anmeldung', ':count Anmeldungen')}
                </p>
                <div className="mt-auto flex flex-wrap gap-2 pt-2">
                    <Button
                        href={event.link}
                        target="_blank"
                        rel="noopener noreferrer"
                        variant="primary"
                        className="flex-1"
                    >
                        Details/Anmelden
                    </Button>
                    {event.edit_url ? (
                        <Button href={event.edit_url} variant="ghost" icon={PencilIcon}>
                            Bearbeiten
                        </Button>
                    ) : null}
                </div>
            </div>
        </article>
    );
}

function LecturerLinks({ lecturer }: { lecturer: NonNullable<CoursesLandingpageProps['course']['lecturer']> }) {
    const links = [
        lecturer.website ? { href: lecturer.website, label: 'Website', icon: GlobeAltIcon } : null,
        lecturer.twitter_username
            ? { href: `https://twitter.com/${lecturer.twitter_username}`, label: 'Twitter', icon: XMarkIcon }
            : null,
        lecturer.nostr ? { href: `https://njump.me/${lecturer.nostr}`, label: 'Nostr', icon: BoltIcon } : null,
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

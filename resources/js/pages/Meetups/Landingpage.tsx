import { Badge, Button, Heading, Modal, Text } from '@fluxui-dev/react';
import {
    ArrowPathIcon,
    ChatBubbleBottomCenterTextIcon,
    ChatBubbleLeftIcon,
    ClockIcon,
    GlobeAltIcon,
    MapPinIcon,
    PaperAirplaneIcon,
    PencilIcon,
    PlusIcon,
    ShieldCheckIcon,
    TrashIcon,
    XMarkIcon,
} from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';

import { CalendarStreamPicker } from '@/components/portal/calendar-stream-picker';
import { CopyCode } from '@/components/portal/copy-code';
import { EmptyState } from '@/components/portal/empty-state';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { IdentityBand } from '@/components/portal/identity-band';
import { LeafletMap } from '@/components/portal/leaflet-map';
import { NostrCalendarAddress } from '@/components/portal/nostr-calendar-address';
import { OsmPlace } from '@/components/portal/osm-place';
import { Panel, Section } from '@/components/portal/section';
import { plateClass, plates } from '@/design/plates';
import { PublicPage } from '@/layouts/public-page';
import { cx } from '@/lib/cx';
import { asDate, asTime, choice, limit } from '@/lib/format';
import type { MeetupsLandingpageProps, UpcomingEvent } from '@/types/pages/meetups';

/**
 * `meetups.landingpage`. Upcoming dates come first at full width (issue #45); the meetup's own story, contacts and
 * location follow in the 8/4 columns.
 */
export default function MeetupsLandingpage({
    seo,
    meetup,
    events,
    leadByMe,
    editUrl,
    createEventUrl,
    calendar,
}: MeetupsLandingpageProps) {
    const place = [meetup.city, meetup.country].filter(Boolean).join(', ');

    return (
        <PublicPage seo={seo}>
            <IdentityBand
                domain="meetups"
                avatar={<EntityAvatar src={meetup.logo} domain="meetups" className="size-24" />}
                title={meetup.name}
                subtitle={place || null}
                actions={
                    <>
                        <CalendarStreamPicker calendar={calendar} instance={1} />
                        {editUrl ? (
                            <Button href={editUrl} icon={PencilIcon}>
                                Meetup bearbeiten
                            </Button>
                        ) : null}
                    </>
                }
            />

            <Section
                data-testid="upcoming-events"
                title="Kommende Veranstaltungen"
                actions={
                    <>
                        {createEventUrl ? (
                            <Button href={createEventUrl} variant="primary" icon={PlusIcon}>
                                Neues Event erstellen
                            </Button>
                        ) : null}
                        <CalendarStreamPicker calendar={calendar} instance={2} />
                    </>
                }
            >
                {events.length > 0 ? (
                    <ul className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                        {events.map((event) => (
                            <li key={event.id} className="flex">
                                <EventCard event={event} />
                            </li>
                        ))}
                    </ul>
                ) : (
                    <EmptyState data-testid="no-upcoming-events">
                        <p className="font-semibold">Keine bevorstehenden Termine</p>
                        {leadByMe ? (
                            <p className="mt-1 text-ink-muted">Besucher sehen an dieser Stelle dasselbe.</p>
                        ) : null}
                    </EmptyState>
                )}
            </Section>

            <div className="grid gap-8 lg:grid-cols-12">
                <div className="flex min-w-0 flex-col gap-8 lg:col-span-8">
                    {meetup.intro_html ? (
                        <Section title="Über uns">
                            <div className="prose" dangerouslySetInnerHTML={{ __html: meetup.intro_html }} />
                        </Section>
                    ) : null}

                    {meetup.latitude !== null && meetup.longitude !== null ? (
                        <Section title="Standort">
                            <LeafletMap
                                label={`Standort von ${meetup.name}`}
                                center={{ latitude: meetup.latitude, longitude: meetup.longitude }}
                                zoom={8}
                                className="h-[clamp(240px,34vh,420px)]"
                                markers={[
                                    {
                                        id: meetup.id,
                                        latitude: meetup.latitude,
                                        longitude: meetup.longitude,
                                        title: meetup.name,
                                        popup: <p className="m-0 font-semibold">{meetup.name}</p>,
                                    },
                                ]}
                            />
                            <Text size="sm" className="font-mono text-ink-muted">
                                Zoom = STRG+Scroll
                            </Text>
                        </Section>
                    ) : null}
                </div>

                <aside className="flex min-w-0 flex-col gap-4 lg:col-span-4">
                    <Panel title="Kontakt & Links">
                        <ContactButtons meetup={meetup} />
                        {meetup.nostr ? (
                            <div className="flex flex-col gap-2">
                                <Heading level={4} size="base">
                                    Nostr
                                </Heading>
                                <CopyCode value={meetup.nostr} data-testid="meetup-nostr-npub" />
                            </div>
                        ) : null}
                        <NostrCalendarAddress address={meetup.nostrAddress} />
                        {meetup.community ? (
                            <div className="flex flex-col gap-1">
                                <Heading level={4} size="base">
                                    Community
                                </Heading>
                                <Text>
                                    {meetup.community === 'bitcoin'
                                        ? 'Allgemeine Bitcoin Community'
                                        : meetup.community === 'einundzwanzig'
                                          ? 'EINUNDZWANZIG Community'
                                          : meetup.community}
                                </Text>
                            </div>
                        ) : null}
                    </Panel>
                </aside>
            </div>
        </PublicPage>
    );
}

function EventCard({ event }: { event: UpcomingEvent }) {
    return (
        <article className="plate-live flex w-full flex-col overflow-hidden rounded-plate border border-line bg-surface-raised shadow-plate">
            <div className={cx('plate plate-across p-2 [--tx-size:8px]', plateClass[plates.meetupEvents.plate])}>
                <div className="plate-scrim flex flex-wrap items-center gap-2 px-3 py-2">
                    <Heading level={3} size="lg" className="font-mono text-xl font-bold tabular-nums">
                        {asDate(event.start)}
                    </Heading>
                    {event.recurrence_group !== null ? (
                        <Badge size="sm" color="zinc" icon={ArrowPathIcon} data-testid="series-badge">
                            Serie
                        </Badge>
                    ) : null}
                </div>
            </div>
            <div className="flex flex-1 flex-col gap-3 p-4">
                <p className="flex items-center gap-2 font-mono font-semibold tabular-nums">
                    <ClockIcon variant="micro" className="size-4 shrink-0" aria-hidden />
                    {`${asTime(event.start)} Uhr`}
                </p>
                {event.osm_name || event.location ? (
                    <div className="flex items-start gap-2">
                        <MapPinIcon variant="micro" className="mt-1 size-4 shrink-0" aria-hidden />
                        <OsmPlace place={event} />
                    </div>
                ) : null}
                {event.description ? <Text className="text-ink-muted">{limit(event.description, 100)}</Text> : null}
                {event.attendees !== null && event.might_attendees !== null ? (
                    <p className="text-sm text-ink-muted">
                        {choice(event.attendees, ':count Zusage', ':count Zusagen')} ·{' '}
                        {choice(event.might_attendees, ':count Vielleicht', ':count Vielleicht')}
                    </p>
                ) : null}
                <div className="mt-auto flex flex-wrap gap-2 pt-2">
                    <Button href={event.url} variant="primary" className="flex-1">
                        Öffnen/RSVP
                    </Button>
                    {event.edit_url ? (
                        <Button href={event.edit_url} variant="ghost" icon={PencilIcon}>
                            Bearbeiten
                        </Button>
                    ) : null}
                    {event.delete_url ? <DeleteEvent event={event} url={event.delete_url} /> : null}
                </div>
            </div>
        </article>
    );
}

function DeleteEvent({ event, url }: { event: UpcomingEvent; url: string }) {
    const name = `delete-event-${event.id}`;

    return (
        <>
            <Modal.Trigger name={name}>
                <Button variant="ghost" icon={TrashIcon}>
                    Entfernen
                </Button>
            </Modal.Trigger>
            <Modal name={name} flyout>
                <div className="flex flex-col gap-6">
                    <div className="flex flex-col gap-2">
                        <Heading size="lg">Event löschen?</Heading>
                        <Text>{`Möchtest du das Event vom ${asDate(event.start)} wirklich löschen?`}</Text>
                        <Text>Diese Aktion kann nicht rückgängig gemacht werden.</Text>
                    </div>
                    <div className="flex justify-end gap-2">
                        <Modal.Close>
                            <Button variant="ghost">Abbrechen</Button>
                        </Modal.Close>
                        <Button variant="danger" onClick={() => router.delete(url, { preserveScroll: true })}>
                            Entfernen
                        </Button>
                    </div>
                </div>
            </Modal>
        </>
    );
}

function ContactButtons({ meetup }: { meetup: MeetupsLandingpageProps['meetup'] }) {
    const contacts = [
        { href: meetup.webpage, label: 'Webseite', icon: GlobeAltIcon },
        { href: meetup.telegram_link, label: 'Telegram', icon: PaperAirplaneIcon },
        {
            href: meetup.twitter_username ? `https://twitter.com/${meetup.twitter_username}` : null,
            label: 'Twitter/X',
            icon: XMarkIcon,
        },
        { href: meetup.matrix_group, label: 'Matrix', icon: ChatBubbleLeftIcon },
        { href: meetup.signal, label: 'Signal', icon: ShieldCheckIcon },
        { href: meetup.simplex, label: 'SimpleX', icon: ChatBubbleBottomCenterTextIcon },
    ].filter((contact): contact is typeof contact & { href: string } => Boolean(contact.href));

    if (contacts.length === 0) return null;

    return (
        <ul className="flex flex-col gap-1">
            {contacts.map(({ href, label, icon }) => (
                <li key={label}>
                    <Button
                        href={href}
                        target="_blank"
                        rel="noopener noreferrer"
                        variant="ghost"
                        icon={icon}
                        align="start"
                        className="w-full"
                    >
                        {label}
                    </Button>
                </li>
            ))}
        </ul>
    );
}

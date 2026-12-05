import { Badge, Button, Heading, Modal, Text } from '@fluxui-dev/react';
import {
    ArrowPathIcon,
    GlobeAltIcon,
    InformationCircleIcon,
    MapPinIcon,
    PencilIcon,
    PlusIcon,
    TrashIcon,
} from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';

import { MatrixIcon, SignalIcon, SimplexIcon, TelegramIcon, XBrandIcon } from '@/components/portal/brand-icons';
import { CalendarStreamPicker } from '@/components/portal/calendar-stream-picker';
import { Callout } from '@/components/portal/callout';
import { CopyCode } from '@/components/portal/copy-code';
import { DateChip } from '@/components/portal/date-chip';
import { EmptyState } from '@/components/portal/empty-state';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { EventCard, eventGrid } from '@/components/portal/event-card';
import { IdentityBand } from '@/components/portal/identity-band';
import { LeafletMap, MapZoomHint } from '@/components/portal/leaflet-map';
import { NostrCalendarAddress } from '@/components/portal/nostr-calendar-address';
import { OsmPlace } from '@/components/portal/osm-place';
import { detailAside, detailGrid, Panel, Section } from '@/components/portal/section';
import { PublicPage } from '@/layouts/public-page';
import { asDate, asTime, limit } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import type { MeetupsLandingpageProps, UpcomingEvent } from '@/types/pages/meetups';

/**
 * `meetups.landingpage`. Upcoming dates lead as a full-width row (issue #45), so one, two or four cards keep a card's
 * width. Below, the story (72ch) and the location sit beside a sticky side column with the next date and the contacts.
 * One calendar CTA, in the band (`calendar-stream-1-*`); the old page repeated it above the dates.
 */
export default function MeetupsLandingpage({
    seo,
    meetup,
    events,
    leadByMe,
    editUrl,
    createEventUrl,
    nostrPublishingNotice,
    calendar,
}: MeetupsLandingpageProps) {
    const { t } = useTranslator();
    const place = [meetup.city, meetup.country].filter(Boolean).join(', ');
    // A series carries one text on every date: said once above the cards instead of three times inside them.
    const descriptions = new Set(events.map((event) => event.description));
    const sharedDescription = events.length > 1 && descriptions.size === 1 ? events[0].description : null;

    return (
        <PublicPage seo={seo}>
            {nostrPublishingNotice && editUrl ? (
                <Callout
                    data-testid="nostr-publishing-notice"
                    icon={InformationCircleIcon}
                    variant="secondary"
                    heading={t('Termine dieses Meetups erscheinen jetzt auf Nostr')}
                >
                    <Callout.Text>
                        {t(
                            'Sie werden öffentlich als Nostr-Kalendereinträge veröffentlicht, damit Teilnehmer auch mit Nostr zusagen können. Du kannst das in den Meetup-Einstellungen abschalten.',
                        )}
                    </Callout.Text>
                    <Callout.Text>
                        <Button href={editUrl} size="sm" icon={PencilIcon}>
                            {t('Zu den Meetup-Einstellungen')}
                        </Button>
                    </Callout.Text>
                </Callout>
            ) : null}

            <IdentityBand
                avatar={<EntityAvatar src={meetup.logo} domain="meetups" className="size-24" />}
                title={meetup.name}
                subtitle={place || null}
                actions={
                    <>
                        <CalendarStreamPicker calendar={calendar} instance={1} />
                        {editUrl ? (
                            <Button href={editUrl} icon={PencilIcon}>
                                {t('Meetup bearbeiten')}
                            </Button>
                        ) : null}
                    </>
                }
            />

            <Section
                data-testid="upcoming-events"
                title={t('Kommende Veranstaltungen')}
                actions={
                    createEventUrl ? (
                        <Button href={createEventUrl} variant="primary" icon={PlusIcon}>
                            {t('Neues Event erstellen')}
                        </Button>
                    ) : null
                }
            >
                {events.length > 0 ? (
                    <>
                        {sharedDescription ? (
                            <Text className="max-w-[72ch] text-ink-muted">{sharedDescription}</Text>
                        ) : null}
                        <ul className={eventGrid}>
                            {events.map((event, index) => (
                                <li key={event.id} className="flex">
                                    <MeetupEventCard
                                        event={event}
                                        next={index === 0}
                                        description={sharedDescription ? null : event.description}
                                    />
                                </li>
                            ))}
                        </ul>
                    </>
                ) : (
                    <EmptyState data-testid="no-upcoming-events">
                        <p className="font-semibold">{t('Keine bevorstehenden Termine')}</p>
                        {leadByMe ? (
                            <p className="text-ink-muted">{t('Besucher sehen an dieser Stelle dasselbe.')}</p>
                        ) : (
                            <p className="text-ink-muted">
                                {t(
                                    'Subscribe to the calendar above and the next date lands in your calendar automatically.',
                                )}
                            </p>
                        )}
                    </EmptyState>
                )}
            </Section>

            <div className={detailGrid}>
                {meetup.intro_html || (meetup.latitude !== null && meetup.longitude !== null) ? (
                    <div className="flex min-w-0 flex-col gap-12">
                        {meetup.intro_html ? (
                            <Section title={t('Über uns')}>
                                <div
                                    className="prose max-w-[72ch]"
                                    dangerouslySetInnerHTML={{ __html: meetup.intro_html }}
                                />
                            </Section>
                        ) : null}

                        {meetup.latitude !== null && meetup.longitude !== null ? (
                            <Section title={t('Standort')}>
                                <LeafletMap
                                    label={t('Location of :name', { name: meetup.name })}
                                    center={{ latitude: meetup.latitude, longitude: meetup.longitude }}
                                    zoom={8}
                                    className="h-[clamp(240px,40vh,440px)]"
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
                                <Text size="sm" className="text-ink-muted">
                                    <MapZoomHint />
                                </Text>
                            </Section>
                        ) : null}
                    </div>
                ) : null}

                <aside className={detailAside}>
                    {events[0] ? <NextDate event={events[0]} count={events.length} /> : null}
                    <Panel title={t('Kontakt & Links')}>
                        <ContactButtons meetup={meetup} />
                        {meetup.nostr ? (
                            <div className="flex flex-col gap-2">
                                <Heading level={4} size="base">
                                    {t('Nostr')}
                                </Heading>
                                <CopyCode value={meetup.nostr} data-testid="meetup-nostr-npub" />
                            </div>
                        ) : null}
                        <NostrCalendarAddress address={meetup.nostrAddress} />
                        {meetup.community ? (
                            <div className="flex flex-col gap-1">
                                <Heading level={4} size="base">
                                    {t('Community')}
                                </Heading>
                                <Text>
                                    {meetup.community === 'bitcoin'
                                        ? t('Allgemeine Bitcoin Community')
                                        : meetup.community === 'einundzwanzig'
                                          ? t('EINUNDZWANZIG Community')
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

/** One date. Only the next date's RSVP is the primary action; the later ones are secondary. */
function MeetupEventCard({
    event,
    next,
    description,
}: {
    event: UpcomingEvent;
    next: boolean;
    description: string | null;
}) {
    const { t, tChoice } = useTranslator();
    return (
        <EventCard
            start={event.start}
            date={asDate(event.start)}
            title={t(':time Uhr', { time: asTime(event.start) })}
            tag={
                event.recurrence_group !== null ? (
                    <Badge size="sm" color="zinc" icon={ArrowPathIcon} data-testid="series-badge">
                        {t('Serie')}
                    </Badge>
                ) : null
            }
            actions={
                <>
                    <Button href={event.url} variant={next ? 'primary' : 'outline'} className="flex-1">
                        {t('Öffnen/RSVP')}
                    </Button>
                    {event.edit_url ? (
                        <Button href={event.edit_url} variant="ghost" icon={PencilIcon}>
                            {t('Bearbeiten')}
                        </Button>
                    ) : null}
                    {event.delete_url ? <DeleteEvent event={event} url={event.delete_url} /> : null}
                </>
            }
        >
            {event.title ? (
                <Text className="font-medium text-ink wrap-anywhere" data-testid="event-title">
                    {event.title}
                </Text>
            ) : null}
            {event.osm_name || event.location ? (
                <div className="flex items-start gap-2">
                    <MapPinIcon className="size-5 shrink-0 text-ink-muted" aria-hidden />
                    <OsmPlace place={event} />
                </div>
            ) : null}
            {description ? <Text className="text-ink-muted">{limit(description, 100)}</Text> : null}
            {event.attendees !== null && event.might_attendees !== null ? (
                <p className="mt-auto flex flex-wrap items-center gap-x-2 text-sm text-ink-muted tabular-nums">
                    <span>{tChoice(':count Zusage|:count Zusagen', event.attendees)}</span>
                    {event.nostr_attendees ? (
                        <span data-testid="nostr-attendees">
                            {t('+:count via Nostr', { count: event.nostr_attendees })}
                        </span>
                    ) : null}
                    <span aria-hidden>·</span>
                    <span>{tChoice(':count Vielleicht|:count Vielleicht', event.might_attendees)}</span>
                    {event.nostr_might_attendees ? (
                        <span data-testid="nostr-might-attendees">
                            {t('+:count via Nostr', { count: event.nostr_might_attendees })}
                        </span>
                    ) : null}
                </p>
            ) : null}
        </EventCard>
    );
}

function DeleteEvent({ event, url }: { event: UpcomingEvent; url: string }) {
    const { t } = useTranslator();
    const name = `delete-event-${event.id}`;

    return (
        <>
            <Modal.Trigger name={name}>
                <Button variant="ghost" icon={TrashIcon}>
                    {t('Entfernen')}
                </Button>
            </Modal.Trigger>
            <Modal name={name} flyout>
                <div className="flex flex-col gap-6">
                    <div className="flex flex-col gap-2">
                        <Heading size="lg">{t('Event löschen?')}</Heading>
                        <Text>{`${t('Möchtest du das Event vom')} ${asDate(event.start)}${event.title ? ` ("${event.title}")` : ''} ${t('wirklich löschen?')}`}</Text>
                        <Text>{t('Diese Aktion kann nicht rückgängig gemacht werden.')}</Text>
                    </div>
                    <div className="flex justify-end gap-2">
                        <Modal.Close>
                            <Button variant="ghost">{t('Abbrechen')}</Button>
                        </Modal.Close>
                        <Button variant="danger" onClick={() => router.delete(url, { preserveScroll: true })}>
                            {t('Entfernen')}
                        </Button>
                    </div>
                </div>
            </Modal>
        </>
    );
}

function ContactButtons({ meetup }: { meetup: MeetupsLandingpageProps['meetup'] }) {
    const { t } = useTranslator();
    const contacts = [
        { href: meetup.webpage, label: t('Webseite'), icon: GlobeAltIcon },
        { href: meetup.telegram_link, label: t('Telegram'), icon: TelegramIcon },
        {
            href: meetup.twitter_username ? `https://twitter.com/${meetup.twitter_username}` : null,
            label: 'Twitter/X',
            icon: XBrandIcon,
        },
        { href: meetup.matrix_group, label: t('Matrix'), icon: MatrixIcon },
        { href: meetup.signal, label: t('Signal'), icon: SignalIcon },
        { href: meetup.simplex, label: t('SimpleX'), icon: SimplexIcon },
    ].filter((contact): contact is typeof contact & { href: string } => Boolean(contact.href));

    if (contacts.length === 0) return null;

    return (
        <ul className="flex flex-col">
            {contacts.map(({ href, label, icon: Icon }) => (
                <li key={label}>
                    <a
                        href={href}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="flex min-h-11 items-center gap-3 rounded-md font-medium text-ink underline-offset-4 hover:underline"
                    >
                        <Icon aria-hidden className="size-5 text-ink-muted" />
                        {label}
                    </a>
                </li>
            ))}
        </ul>
    );
}

/** The side column's answer to "when next?", still in view while the story and the map scroll past. */
function NextDate({ event, count }: { event: UpcomingEvent; count: number }) {
    const { t, tChoice } = useTranslator();
    return (
        <section
            aria-label={t('Nächster Termin')}
            className="flex flex-col gap-3 rounded-card border border-line bg-surface-raised p-6"
        >
            <p className="text-sm font-semibold text-ink-muted">{t('Nächster Termin')}</p>
            <DateChip href={event.url}>{`${asDate(event.start)} ${asTime(event.start)}`}</DateChip>
            {event.osm_name || event.location ? <OsmPlace place={event} /> : null}
            <p className="text-sm text-ink-muted tabular-nums">
                {tChoice(':count date planned|:count dates planned', count)}
            </p>
        </section>
    );
}

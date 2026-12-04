import { Avatar, Badge, Button, Field, Heading, Input, Text } from '@fluxui-dev/react';
import {
    ArrowLeftIcon,
    ArrowPathIcon,
    ArrowTopRightOnSquareIcon,
    CheckIcon,
    ClockIcon,
    ExclamationTriangleIcon,
    EyeSlashIcon,
    MapPinIcon,
    QuestionMarkCircleIcon,
    XMarkIcon,
} from '@fluxui-dev/react/icons';
import { Link, useForm } from '@inertiajs/react';

import { Callout } from '@/components/portal/callout';
import { bandFrame, ColourPanel } from '@/components/plate';
import { CalendarLeaf } from '@/components/portal/calendar-leaf';
import { CalendarStreamPicker } from '@/components/portal/calendar-stream-picker';
import { DateChip } from '@/components/portal/date-chip';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { LeafletMap } from '@/components/portal/leaflet-map';
import { NostrCalendarAddress } from '@/components/portal/nostr-calendar-address';
import { OsmPlace } from '@/components/portal/osm-place';
import { Panel } from '@/components/portal/section';
import { PublicPage } from '@/layouts/public-page';
import { cx } from '@/lib/cx';
import { asDate, asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import { ownPhoto } from '@/lib/avatar';
import type { Attendee, MeetupsEventProps } from '@/types/pages/meetups';
import type { LocalMoment } from '@/types/pages/shared';

/**
 * `meetups.landingpage-event`: one date of a meetup, with the RSVP a guest can use without an account. The meetup
 * is the page's title and the date its lead line.
 */
export default function MeetupsEvent({
    seo,
    meetup,
    event,
    rsvpEnabled,
    attendeesPublic,
    canSeeAttendees,
    willShowUp,
    perhapsShowUp,
    name,
    attendees,
    mightAttendees,
    nostrAttendees,
    nostrMightAttendees,
    rsvpUrl,
    calendar,
}: MeetupsEventProps) {
    const { t } = useTranslator();
    const place = [meetup.city, meetup.country].filter(Boolean).join(', ');
    const hasVenue = event.osm_lat !== null && event.osm_lon !== null;
    const hasMore =
        Boolean(event.description) ||
        event.nostrAddress !== null ||
        (canSeeAttendees && !attendeesPublic) ||
        attendees.length > 0 ||
        mightAttendees.length > 0 ||
        nostrAttendees > 0 ||
        nostrMightAttendees > 0;

    return (
        <PublicPage seo={seo}>
            <nav aria-label={t('Breadcrumbs')} className="text-sm text-ink-muted">
                <ol className="flex flex-wrap items-center gap-2">
                    <li>
                        <Link
                            href={meetup.url}
                            className="rounded-sm text-ink underline underline-offset-4 hover:decoration-accent-content"
                        >
                            {meetup.name}
                        </Link>
                    </li>
                    <li aria-hidden>/</li>
                    <li aria-current="page" className="font-mono tabular-nums">
                        {asDate(event.start)}
                    </li>
                </ol>
            </nav>

            {/*
             * Source order is reading order at every width: band, when and where, the RSVP column, then the rest. On a
             * phone that puts the RSVP right under the facts; from lg the side column is placed in column 2 across
             * all rows (grid placement, not `order`, so focus and screen readers follow what is seen) and sticks.
             */}
            <div className={eventGrid}>
                <header className={cx(bandFrame, 'lg:col-start-1')}>
                    <ColourPanel domain="meetupEvents" />
                    {/*
                     * The leaf sits beside the name only where the band is wide and has no colour panel beside it
                     * (sm to md); elsewhere it stands above, so "Einundzwanzig" (13 characters at 30px) never splits.
                     */}
                    <div className="flex min-w-0 flex-col items-start gap-4 p-6 sm:flex-row sm:items-center sm:gap-6 sm:p-8 md:flex-col md:items-start md:gap-4">
                        <CalendarLeaf moment={event.start} domain="meetupEvents" className="w-20" />
                        <div className="flex min-w-0 flex-col gap-2">
                            {/* The page's subject is the meetup; the date is its lead, said once (2.4.6). */}
                            <Heading
                                level={1}
                                size="xl"
                                className="font-display text-2xl leading-display font-bold tracking-display wrap-break-word sm:text-3xl"
                            >
                                {meetup.name}
                            </Heading>
                            <p className="font-mono text-lg font-medium text-ink tabular-nums" data-testid="event-lead">
                                {asDateTime(event.start)}
                            </p>
                            {event.recurrence_group !== null ? (
                                <p data-testid="series-note" className="flex items-start gap-2 text-sm text-ink-muted">
                                    <ArrowPathIcon variant="micro" className="mt-1 size-4 shrink-0" aria-hidden />
                                    <span>{t('Dieser Termin gehört zu einer wiederkehrenden Serie.')}</span>
                                </p>
                            ) : null}
                        </div>
                    </div>
                </header>

                <div className="flex flex-col gap-6 rounded-plate border border-line bg-surface-raised p-6 sm:p-8 lg:col-start-1">
                    <div className="grid grid-cols-1 gap-6 sm:grid-cols-2">
                        {/* The lead line already says date and time; the card adds the zone's UTC offset instead. */}
                        <div className="flex items-start gap-3">
                            <ClockIcon className="mt-0.5 size-5 shrink-0 text-ink-muted" aria-hidden />
                            <div>
                                <p className="font-semibold">{t('Zeitzone')}</p>
                                <p className="tabular-nums" data-testid="event-zone">
                                    {zoneWithOffset(event.start)}
                                </p>
                            </div>
                        </div>
                        {event.osm_name || event.location ? (
                            <div className="flex min-w-0 items-start gap-3">
                                <MapPinIcon className="mt-0.5 size-5 shrink-0 text-ink-muted" aria-hidden />
                                <div className="min-w-0">
                                    <p className="font-semibold">{t('Ort')}</p>
                                    <OsmPlace place={event} showAddress />
                                </div>
                            </div>
                        ) : null}
                    </div>
                    {event.link ? (
                        <div>
                            <Button
                                href={event.link}
                                target="_blank"
                                rel="noopener noreferrer"
                                icon={ArrowTopRightOnSquareIcon}
                            >
                                {t('Mehr Informationen')}
                            </Button>
                        </div>
                    ) : null}
                </div>

                <aside className="flex min-w-0 flex-col gap-6 lg:sticky lg:top-8 lg:col-start-2 lg:row-span-4 lg:row-start-1 lg:gap-4 lg:self-start">
                    {rsvpEnabled ? (
                        <Rsvp rsvpUrl={rsvpUrl} name={name} willShowUp={willShowUp} perhapsShowUp={perhapsShowUp} />
                    ) : null}

                    <Panel title={meetup.name} className="sm:p-8 lg:p-6">
                        <div className="flex items-center gap-4">
                            <EntityAvatar src={meetup.logo} domain="meetups" className="size-20" />
                            <div className="flex min-w-0 flex-col gap-2">
                                {place ? <Text className="text-ink-muted">{place}</Text> : null}
                                <DateChip
                                    domain="meetups"
                                    href={meetup.url}
                                    aria-label={t('Go to meetup :name', { name: meetup.name })}
                                >
                                    {t('Go to meetup')}
                                </DateChip>
                            </div>
                        </div>
                        <CalendarStreamPicker calendar={calendar} instance={1} />
                    </Panel>

                    {hasVenue ? (
                        <section className="hidden flex-col gap-2 md:flex">
                            <Heading level={2} size="lg" className="text-lg font-semibold">
                                {t('Anfahrt')}
                            </Heading>
                            <LeafletMap
                                still
                                label={t('Anfahrt')}
                                center={{ latitude: event.osm_lat ?? 0, longitude: event.osm_lon ?? 0 }}
                                zoom={16}
                                className="h-56"
                                markers={[
                                    {
                                        id: event.id,
                                        latitude: event.osm_lat ?? 0,
                                        longitude: event.osm_lon ?? 0,
                                        title: event.osm_name ?? event.location ?? meetup.name,
                                    },
                                ]}
                            />
                            <a
                                href={
                                    event.osm_type && event.osm_id
                                        ? `https://www.openstreetmap.org/${event.osm_type}/${event.osm_id}`
                                        : `https://www.openstreetmap.org/?mlat=${event.osm_lat}&mlon=${event.osm_lon}#map=17/${event.osm_lat}/${event.osm_lon}`
                                }
                                target="_blank"
                                rel="noopener noreferrer"
                                className="inline-flex min-h-10 items-center gap-1 self-start rounded-sm text-sm font-medium text-ink underline underline-offset-4 hover:decoration-accent-content"
                            >
                                {t('Auf OpenStreetMap öffnen')}
                                <ArrowTopRightOnSquareIcon variant="micro" className="size-4" aria-hidden />
                            </a>
                        </section>
                    ) : null}
                </aside>

                {hasMore ? (
                    <div className="flex flex-col gap-6 rounded-plate border border-line bg-surface-raised p-6 sm:p-8 lg:col-start-1 [&>:first-child]:border-t-0 [&>:first-child]:pt-0">
                        {event.description ? (
                            <div className="flex flex-col gap-2 border-t border-line pt-6">
                                <Heading level={2} size="lg" className="text-lg font-semibold">
                                    {t('Beschreibung')}
                                </Heading>
                                <Text className="max-w-prose whitespace-pre-wrap wrap-anywhere text-ink">
                                    {event.description}
                                </Text>
                            </div>
                        ) : null}

                        {event.nostrAddress !== null ? (
                            <div className="grid grid-cols-1">
                                <NostrCalendarAddress address={event.nostrAddress} />
                            </div>
                        ) : null}

                        {canSeeAttendees && !attendeesPublic ? (
                            <Callout variant="secondary" icon={EyeSlashIcon} inline>
                                <Callout.Heading>{t('Teilnehmerliste ist öffentlich verborgen')}</Callout.Heading>
                                <Callout.Text>
                                    {t('Nur du und weitere Leader sehen, wer sich angemeldet hat.')}
                                </Callout.Text>
                            </Callout>
                        ) : null}

                        <AttendeeList
                            title={t('Zusagen')}
                            people={attendees}
                            nostr={nostrAttendees}
                            testId="nostr-attendees"
                        />
                        <AttendeeList
                            title={t('Vielleicht')}
                            people={mightAttendees}
                            nostr={nostrMightAttendees}
                            testId="nostr-might-attendees"
                            outline
                        />
                    </div>
                ) : null}

                <div className="lg:col-start-1">
                    <Button href={meetup.url} variant="ghost" icon={ArrowLeftIcon}>
                        {t('Zurück zum Meetup')}
                    </Button>
                </div>
            </div>
        </PublicPage>
    );
}

/** `detailGrid`'s columns. Column-1 items are placed one row each; the side column spans those rows, so it can stick. */
const eventGrid =
    'grid grid-cols-[minmax(0,1fr)] items-start gap-6 lg:grid-cols-[minmax(0,1fr)_20rem] lg:gap-8 2xl:grid-cols-[minmax(0,1fr)_22rem]';

type RsvpProps = Pick<MeetupsEventProps, 'rsvpUrl' | 'name' | 'willShowUp' | 'perhapsShowUp'>;

/** The old RSVP block: a name (typed by a guest, prefilled for an account) and three answers. */
function Rsvp({ rsvpUrl, name, willShowUp, perhapsShowUp }: RsvpProps) {
    const { t } = useTranslator();
    const { auth, loginUrl } = useShared();
    const form = useForm<{ name: string; answer: 'yes' | 'maybe' | 'no' }>({ name, answer: 'yes' });

    const answer = (value: 'yes' | 'maybe' | 'no') => {
        form.transform((data) => ({ ...data, answer: value }));
        form.post(rsvpUrl, { preserveScroll: true });
    };

    return (
        <section
            className="flex flex-col gap-4 rounded-plate border border-line bg-surface-raised p-6 sm:p-8 lg:p-6"
            aria-labelledby="rsvp-heading"
        >
            <Heading level={2} size="lg" id="rsvp-heading" className="text-lg font-semibold">
                {t('Teilnahme')}
            </Heading>
            {auth.user === null ? (
                <Callout
                    variant="warning"

                    icon={ExclamationTriangleIcon}
                    inline
                    actions={<Button href={loginUrl}>{t('Log in')}</Button>}
                >
                    <Callout.Heading>
                        {t('Du bist nicht eingloggt und musst deshalb den Namen selbst eintippen.')}
                    </Callout.Heading>
                </Callout>
            ) : null}
            <Field>
                <Field.Label>{t('Dein Name')}</Field.Label>
                <Input
                    type="text"
                    name="name"
                    autoComplete="name"
                    placeholder={t('Name eingeben')}
                    value={form.data.name}
                    onValueChange={(value) => form.setData('name', String(value))}
                    invalid={Boolean(form.errors.name)}
                />
                <Field.Error message={form.errors.name} />
            </Field>
            <div className="flex flex-wrap gap-2">
                <Button
                    variant="primary"
                    icon={CheckIcon}
                    aria-pressed={willShowUp}
                    loading={form.processing}
                    onClick={() => answer('yes')}
                    className="flex-1"
                >
                    {t('Ich komme')}
                </Button>
                <Button
                    variant={perhapsShowUp ? 'filled' : 'outline'}
                    icon={QuestionMarkCircleIcon}
                    aria-pressed={perhapsShowUp}
                    loading={form.processing}
                    onClick={() => answer('maybe')}
                >
                    {t('Vielleicht')}
                </Button>
                {willShowUp || perhapsShowUp ? (
                    <Button variant="outline" icon={XMarkIcon} loading={form.processing} onClick={() => answer('no')}>
                        {t('Absagen')}
                    </Button>
                ) : null}
            </div>
        </section>
    );
}

/** `nostr` counts the RSVPs of keys linked to no account: never named, only "+N via Nostr" after the heading. */
function AttendeeList({
    title,
    people,
    nostr,
    testId,
    outline = false,
}: {
    title: string;
    people: Attendee[];
    nostr: number;
    testId: string;
    outline?: boolean;
}) {
    const { t } = useTranslator();
    if (people.length === 0 && nostr === 0) return null;

    return (
        <section className="flex flex-col gap-2 border-t border-line pt-6">
            <Heading level={2} size="lg" className="text-lg font-semibold">
                {`${title} (${people.length})`}
                {nostr > 0 ? (
                    <span className="ms-2 text-sm font-normal text-ink-muted" data-testid={testId}>
                        {t('+:count via Nostr', { count: nostr })}
                    </span>
                ) : null}
            </Heading>
            <ul className="flex flex-wrap gap-2">
                {people.map((person) => (
                    <li key={person.id} className="max-w-full min-w-0">
                        {person.user ? (
                            <span className="flex max-w-full items-center gap-2 rounded-full bg-surface-sunken py-1 ps-1 pe-3">
                                <Avatar
                                    size="xs"
                                    circle
                                    name={person.name}
                                    src={ownPhoto(person.user.profile_photo_url)}
                                    alt=""
                                />
                                <span className="truncate text-sm">{person.name}</span>
                            </span>
                        ) : (
                            <Badge
                                variant={outline ? 'default' : 'solid'}
                                color="zinc"
                                className={outline ? 'max-w-full bg-transparent ring-1 ring-line-strong' : 'max-w-full'}
                            >
                                <span className="truncate">{person.name}</span>
                            </Badge>
                        )}
                    </li>
                ))}
            </ul>
        </section>
    );
}

/** `CET +01:00`: the zone the lead line names, with its UTC offset read from the moment's ISO string. */
function zoneWithOffset(moment: LocalMoment): string {
    const offset = /([+-]\d{2}:\d{2})$/.exec(moment.iso)?.[1];
    return offset ? `${moment.zone} ${offset}` : moment.zone;
}

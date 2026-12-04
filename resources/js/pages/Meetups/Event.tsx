import { Avatar, Badge, Button, Callout, Field, Heading, Input, Text } from '@fluxui-dev/react';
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

import { bandFrame, ColourPanel } from '@/components/plate';
import { CalendarLeaf } from '@/components/portal/calendar-leaf';
import { CalendarStreamPicker } from '@/components/portal/calendar-stream-picker';
import { DateChip } from '@/components/portal/date-chip';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { LeafletMap } from '@/components/portal/leaflet-map';
import { NostrCalendarAddress } from '@/components/portal/nostr-calendar-address';
import { OsmPlace } from '@/components/portal/osm-place';
import { detailAside, detailGrid, Panel } from '@/components/portal/section';
import { PublicPage } from '@/layouts/public-page';
import { asDate, asDateTime, asTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { Attendee, MeetupsEventProps } from '@/types/pages/meetups';

/**
 * `meetups.landingpage-event`: one date of a meetup, with the RSVP a guest can use without an account. The date is
 * the page's title; the meetup it belongs to is the way back.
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
    rsvpUrl,
    calendar,
}: MeetupsEventProps) {
    const { t } = useTranslator();
    const place = [meetup.city, meetup.country].filter(Boolean).join(', ');
    const hasVenue = event.osm_lat !== null && event.osm_lon !== null;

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

            <div className={detailGrid}>
                <article className="flex min-w-0 flex-col gap-6">
                    <header className={bandFrame}>
                        <ColourPanel domain="meetupEvents" />
                        <div className="flex min-w-0 items-center gap-6 p-6 sm:p-8">
                            <CalendarLeaf moment={event.start} domain="meetupEvents" className="w-20" />
                            <div className="flex min-w-0 flex-col gap-2">
                                <Heading
                                    level={1}
                                    size="xl"
                                    className="font-mono text-2xl font-bold tracking-display tabular-nums sm:text-3xl"
                                >
                                    {asDateTime(event.start)}
                                </Heading>
                                {event.recurrence_group !== null ? (
                                    <p
                                        data-testid="series-note"
                                        className="flex items-start gap-2 text-sm text-ink-muted"
                                    >
                                        <ArrowPathIcon variant="micro" className="mt-1 size-4 shrink-0" aria-hidden />
                                        <span>{t('Dieser Termin gehört zu einer wiederkehrenden Serie.')}</span>
                                    </p>
                                ) : null}
                            </div>
                        </div>
                    </header>

                    <div className="flex flex-col gap-6 rounded-plate border border-line bg-surface-raised p-6 sm:p-8">
                        <div className="grid grid-cols-1 gap-6 sm:grid-cols-2">
                            <div className="flex items-start gap-3">
                                <ClockIcon className="mt-0.5 size-5 shrink-0 text-ink-muted" aria-hidden />
                                <div>
                                    <p className="text-lg font-semibold tabular-nums">
                                        {t(':time Uhr', { time: asTime(event.start) })}
                                    </p>
                                    <p className="text-sm text-ink-muted tabular-nums">{asDate(event.start)}</p>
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

                        <div className="grid grid-cols-1">
                            <NostrCalendarAddress address={event.nostrAddress} />
                        </div>

                        {canSeeAttendees && !attendeesPublic ? (
                            <Callout variant="secondary" icon={EyeSlashIcon} inline>
                                <Callout.Heading>{t('Teilnehmerliste ist öffentlich verborgen')}</Callout.Heading>
                                <Callout.Text>
                                    {t('Nur du und weitere Leader sehen, wer sich angemeldet hat.')}
                                </Callout.Text>
                            </Callout>
                        ) : null}

                        <AttendeeList title={t('Zusagen')} people={attendees} />
                        <AttendeeList title={t('Vielleicht')} people={mightAttendees} outline />
                    </div>

                    <div>
                        <Button href={meetup.url} variant="ghost" icon={ArrowLeftIcon}>
                            {t('Zurück zum Meetup')}
                        </Button>
                    </div>
                </article>

                <aside className={detailAside}>
                    {rsvpEnabled ? (
                        <Rsvp rsvpUrl={rsvpUrl} name={name} willShowUp={willShowUp} perhapsShowUp={perhapsShowUp} />
                    ) : null}

                    <Panel title={meetup.name}>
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
            </div>
        </PublicPage>
    );
}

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
            className="flex flex-col gap-4 rounded-plate border border-line bg-surface-raised p-6"
            aria-labelledby="rsvp-heading"
        >
            <Heading level={2} size="lg" id="rsvp-heading" className="text-lg font-semibold">
                {t('Teilnahme')}
            </Heading>
            {auth.user === null ? (
                <Callout
                    variant="warning"
                    className="callout-warn"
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

function AttendeeList({ title, people, outline = false }: { title: string; people: Attendee[]; outline?: boolean }) {
    if (people.length === 0) return null;

    return (
        <section className="flex flex-col gap-2 border-t border-line pt-6">
            <Heading level={2} size="lg" className="text-lg font-semibold">
                {`${title} (${people.length})`}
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
                                    src={person.user.profile_photo_url ?? undefined}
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

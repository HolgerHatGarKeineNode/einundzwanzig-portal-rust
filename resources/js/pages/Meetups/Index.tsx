import { Badge, Button, Table, Text } from '@fluxui-dev/react';
import { CalendarIcon, PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { BandLead } from '@/components/portal/band-lead';
import { CalendarStreamPicker } from '@/components/portal/calendar-stream-picker';
import { DateChip } from '@/components/portal/date-chip';
import { EmptyState, ResetSearch } from '@/components/portal/empty-state';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { RegionChooser } from '@/components/portal/region-chooser';
import { SearchField } from '@/components/portal/search-field';
import { SocialLinks } from '@/components/portal/social-links';
import { PublicPage } from '@/layouts/public-page';
import { asDate, asDateTime, choice } from '@/lib/format';
import type { MeetupRow, MeetupsIndexProps } from '@/types/pages/meetups';

/** `meetups.index`, `meetups.index-all` and `meetups.index-region`. */
export default function MeetupsIndex({
    seo,
    meetups,
    search,
    regionName,
    regionChooser,
    calendar,
    createUrl,
    countryUrl,
}: MeetupsIndexProps) {
    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="meetups"
                title={regionName ? `Meetups in ${regionName}` : 'Meetups'}
                description={
                    <BandLead total={meetups.total} one="Meetup" many="Meetups" search={search}>
                        Bitcoin-Stammtische mit Terminen, Kontakten und Kalender.
                    </BandLead>
                }
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            Meetup erstellen
                        </Button>
                    ) : null
                }
            />

            <div className="flex flex-col gap-3 md:flex-row md:flex-wrap md:items-center">
                <RegionChooser chooser={regionChooser} className="md:w-64" />
                <CalendarStreamPicker calendar={calendar} instance={1} />
                <SearchField
                    value={search}
                    label="Meetups durchsuchen"
                    placeholder="Suche nach Meetups..."
                    className="md:ms-auto md:w-80"
                />
            </div>

            {meetups.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>Name</Table.Column>
                        <Table.Column>Aktivität</Table.Column>
                        <Table.Column>Nächster Termin</Table.Column>
                        <Table.Column>Links</Table.Column>
                        <Table.Column>Aktionen</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {meetups.data.map((meetup) => (
                            <Row key={meetup.id} meetup={meetup} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={meetups} />

            {meetups.data.length === 0 && !regionName ? (
                <EmptyState action={search ? <ResetSearch /> : null}>
                    <p className="font-semibold">Keine Meetups gefunden</p>
                    <p className="text-ink-muted">
                        {search ? `Für „${search}“ gibt es keinen Treffer.` : 'Hier ist noch nichts eingetragen.'}
                    </p>
                </EmptyState>
            ) : null}

            {regionName && meetups.data.length === 0 ? (
                <EmptyState
                    action={
                        <Button href={countryUrl} variant="primary">
                            Alle Meetups im Land anzeigen
                        </Button>
                    }
                >
                    {`Noch keine Meetups in ${regionName}.`}
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

function Row({ meetup }: { meetup: MeetupRow }) {
    const place = [meetup.city, meetup.country, meetup.region].filter(Boolean);

    return (
        <Table.Row data-testid="meetup-row" data-active={meetup.is_active ? 'true' : 'false'}>
            <Table.Cell variant="strong">
                <div className="flex items-center gap-4">
                    <Link href={meetup.url} tabIndex={-1} aria-hidden className="plate-live rounded-lg">
                        <EntityAvatar
                            src={meetup.logo}
                            domain="meetups"
                            muted={!meetup.is_active}
                            className="size-16"
                        />
                    </Link>
                    <div className="flex min-w-0 flex-col gap-1">
                        <Link
                            href={meetup.url}
                            aria-label={`Meetup ${meetup.name} öffnen`}
                            className="rounded-sm text-base font-semibold wrap-anywhere text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                        >
                            {meetup.name}
                        </Link>
                        {place.length > 0 ? (
                            <Text size="sm" className="text-ink-muted">
                                {place.join(' | ')}
                            </Text>
                        ) : null}
                    </div>
                </div>
            </Table.Cell>
            <Table.Cell>
                <div className="flex flex-col items-start gap-1">
                    {meetup.is_active ? (
                        <Badge color="green" size="sm">
                            Aktiv
                        </Badge>
                    ) : (
                        <Badge color="zinc" size="sm">
                            Inaktiv
                        </Badge>
                    )}
                    <span className="text-sm text-ink-muted">
                        {meetup.last_event_at ? (
                            <>
                                Letztes Event:{' '}
                                <span className="font-mono whitespace-nowrap tabular-nums">
                                    {asDate(meetup.last_event_at)}
                                </span>
                            </>
                        ) : (
                            'Noch kein Event'
                        )}
                    </span>
                </div>
            </Table.Cell>
            <Table.Cell>
                {meetup.next_event ? (
                    <div className="flex flex-col items-start gap-1">
                        <DateChip
                            domain="meetupEvents"
                            href={meetup.next_event.url}
                            aria-label={`Event am ${asDateTime(meetup.next_event.start)} öffnen`}
                        >
                            {asDateTime(meetup.next_event.start)}
                        </DateChip>
                        <span className="text-sm text-ink-muted">
                            {choice(meetup.next_event.attendees, ':count Zusage', ':count Zusagen')} ·{' '}
                            {choice(meetup.next_event.might_attendees, ':count Vielleicht', ':count Vielleicht')}
                        </span>
                    </div>
                ) : (
                    <span className="text-sm text-ink-muted">Kein Termin geplant</span>
                )}
            </Table.Cell>
            <Table.Cell>
                <SocialLinks links={meetup} meetupName={meetup.name} />
            </Table.Cell>
            <Table.Cell>
                <div className="flex flex-col items-start gap-2">
                    {meetup.edit_url ? (
                        <Button href={meetup.edit_url} size="sm" variant="filled" icon={PencilIcon}>
                            Bearbeiten
                        </Button>
                    ) : null}
                    {meetup.create_event_url ? (
                        <Button href={meetup.create_event_url} size="sm" variant="filled" icon={CalendarIcon}>
                            Neues Event erstellen
                        </Button>
                    ) : null}
                    {!meetup.edit_url && !meetup.create_event_url ? <GuestLogin /> : null}
                </div>
            </Table.Cell>
        </Table.Row>
    );
}

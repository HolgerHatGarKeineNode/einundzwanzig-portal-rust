import { Button, Table, Text } from '@fluxui-dev/react';
import { CalendarIcon, PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';

import { StatusBadge } from '@/components/portal/status-badge';
import { PageHeader } from '@/components/page-header';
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
import { asDate, asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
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
    const { t, tChoice } = useTranslator();
    const { auth } = useShared();
    // The column only stands when it holds something: a guest's login link or a row the viewer may edit.
    const actions = !auth.user || meetups.data.some((meetup) => meetup.edit_url || meetup.create_event_url);
    return (
        <PublicPage seo={seo}>
            <PageHeader
                title={regionName ? t('Meetups in :region', { region: regionName }) : t('Meetups')}
                description={
                    <BandLead total={meetups.total} label={tChoice('meetup|meetups', meetups.total)} search={search}>
                        {t('Bitcoin meetups with dates, contacts and calendar.')}
                    </BandLead>
                }
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            {t('Meetup erstellen')}
                        </Button>
                    ) : null
                }
            />

            <div className="flex flex-col gap-3 md:flex-row md:flex-wrap md:items-center">
                <RegionChooser chooser={regionChooser} className="md:w-64" />
                <CalendarStreamPicker calendar={calendar} instance={1} />
                <SearchField
                    value={search}
                    label={t('Search meetups')}
                    placeholder={t('Suche nach Meetups...')}
                    className="md:ms-auto md:w-80"
                />
            </div>

            {meetups.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>{t('Name')}</Table.Column>
                        <Table.Column>{t('Aktivität')}</Table.Column>
                        <Table.Column>{t('Nächster Termin')}</Table.Column>
                        <Table.Column>{t('Links')}</Table.Column>
                        {actions ? <Table.Column>{t('Aktionen')}</Table.Column> : null}
                    </Table.Columns>
                    <Table.Rows>
                        {meetups.data.map((meetup) => (
                            <Row key={meetup.id} meetup={meetup} actions={actions} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={meetups} />

            {meetups.data.length === 0 && !regionName ? (
                <EmptyState action={search ? <ResetSearch /> : null}>
                    <p className="font-semibold">{t('No meetups found')}</p>
                    <p className="text-ink-muted">
                        {search ? t('No results for “:search”.', { search }) : t('Nothing has been added here yet.')}
                    </p>
                </EmptyState>
            ) : null}

            {regionName && meetups.data.length === 0 ? (
                <EmptyState
                    action={
                        <Button href={countryUrl} variant="primary">
                            {t('Show all meetups in the country')}
                        </Button>
                    }
                >
                    {t('No meetups in :region yet.', { region: regionName })}
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

function Row({ meetup, actions }: { meetup: MeetupRow; actions: boolean }) {
    const { t, tChoice } = useTranslator();
    const place = [meetup.city, meetup.country, meetup.region].filter(Boolean);

    return (
        <Table.Row data-testid="meetup-row" data-active={meetup.is_active ? 'true' : 'false'}>
            <Table.Cell variant="strong">
                <div className="flex items-center gap-4">
                    <Link href={meetup.url} tabIndex={-1} aria-hidden className="rounded-lg">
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
                            aria-label={t('Meetup :name öffnen', { name: meetup.name })}
                            title={meetup.name}
                            className="rounded-sm text-base font-semibold wrap-anywhere text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                        >
                            {meetup.short_name}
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
                {/* Active is the default, so only the exception carries a badge. */}
                <div className="flex flex-col items-start gap-1">
                    {meetup.is_active ? null : (
                        <StatusBadge tone="neutral" size="sm">
                            {t('Inaktiv')}
                        </StatusBadge>
                    )}
                    <span className="text-sm whitespace-nowrap text-ink-muted">
                        {meetup.last_event_at ? (
                            <>
                                {t('Letztes Event')}:{' '}
                                <span className="font-mono tabular-nums">{asDate(meetup.last_event_at)}</span>
                            </>
                        ) : (
                            t('Noch kein Event')
                        )}
                    </span>
                </div>
            </Table.Cell>
            <Table.Cell>
                {meetup.next_event ? (
                    <div className="flex flex-col items-start gap-1">
                        {meetup.next_event.title ? (
                            <span className="text-sm font-medium wrap-anywhere" data-testid="event-title">
                                {meetup.next_event.title}
                            </span>
                        ) : null}
                        <DateChip
                            href={meetup.next_event.url}
                            aria-label={t('Event am :date öffnen', { date: asDateTime(meetup.next_event.start) })}
                        >
                            {asDateTime(meetup.next_event.start)}
                        </DateChip>
                        <span className="text-sm text-ink-muted">
                            {tChoice(':count Zusage|:count Zusagen', meetup.next_event.attendees)} ·{' '}
                            {tChoice(':count Vielleicht|:count Vielleicht', meetup.next_event.might_attendees)}
                        </span>
                    </div>
                ) : (
                    <span className="text-sm text-ink-muted">{t('No date planned')}</span>
                )}
            </Table.Cell>
            <Table.Cell>
                <SocialLinks links={meetup} meetupName={meetup.name} />
            </Table.Cell>
            {actions ? (
                <Table.Cell>
                    <div className="flex flex-col items-start gap-2">
                        {meetup.edit_url ? (
                            <Button href={meetup.edit_url} size="sm" icon={PencilIcon}>
                                {t('Bearbeiten')}
                            </Button>
                        ) : null}
                        {meetup.create_event_url ? (
                            <Button href={meetup.create_event_url} size="sm" icon={CalendarIcon}>
                                {t('Neues Event erstellen')}
                            </Button>
                        ) : null}
                        {!meetup.edit_url && !meetup.create_event_url ? <GuestLogin /> : null}
                    </div>
                </Table.Cell>
            ) : null}
        </Table.Row>
    );
}

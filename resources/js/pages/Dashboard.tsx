import { Button, Heading, Modal, Text } from '@fluxui-dev/react';
import { CalendarDaysIcon, PencilSquareIcon, PlusIcon, TrashIcon } from '@fluxui-dev/react/icons';
import { Link, router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { PageHeader } from '@/components/page-header';
import { EmptyState } from '@/components/portal/empty-state';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { Sparkline } from '@/components/portal/sparkline';
import { Panel } from '@/components/portal/section';
import { StatusBadge } from '@/components/portal/status-badge';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime, fromNow } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';
import type { Activity, DashboardProps, MyMeetup } from '@/types/pages/dashboard';
import type { LocalMoment } from '@/types/pages/shared';

function Flag({ src, code }: { src: string; code: string }) {
    return <img src={src} alt={code.toUpperCase()} className="inline-block h-3 w-4 shrink-0 rounded-xs" />;
}

/**
 * `dashboard` (`livewire/dashboard.blade.php` with its three lazy cards): my next dates and my meetups, then the
 * top countries, the top meetups and the newest activity.
 */
export default function Dashboard({
    seo,
    upcomingEvents,
    myMeetups,
    availableMeetups,
    meetupsUrl,
    topCountries,
    topMeetups,
    activities,
    now,
}: DashboardProps) {
    const { t, tChoice } = useTranslator();
    const { country } = useShared();
    const meetupsList = `/${country}/meetups`;
    return (
        <PublicPage seo={seo}>
            <PageHeader title={t('Dashboard')} />
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-2">
                <Panel title={t('Meine nächsten Meetup Termine')}>
                    {upcomingEvents.length === 0 ? (
                        <EmptyState
                            compact
                            data-testid="dashboard-no-events"
                            action={
                                <Link
                                    href={meetupsList}
                                    className="text-sm font-medium text-accent-content underline underline-offset-4"
                                >
                                    {t('Meetups finden')}
                                </Link>
                            }
                        >
                            {t('Keine bevorstehenden Termine')}
                        </EmptyState>
                    ) : (
                        <ul className="flex flex-col divide-y divide-line">
                            {upcomingEvents.map((event) => (
                                <li key={event.id}>
                                    <Link href={event.url} className="flex items-center gap-3 py-3">
                                        <EntityAvatar src={event.logo} domain="meetups" className="size-10" />
                                        <span className="flex min-w-0 flex-col">
                                            <span className="truncate font-medium text-ink">{event.meetup_name}</span>
                                            {event.title ? (
                                                <span className="text-sm wrap-anywhere" data-testid="event-title">
                                                    {event.title}
                                                </span>
                                            ) : null}
                                            <span
                                                className="flex items-center gap-1 text-sm text-ink-muted"
                                                data-testid="dashboard-event-place"
                                            >
                                                <Flag src={event.flag} code={event.country_code} />
                                                {`${event.city}, ${event.country}`}
                                            </span>
                                            <span className="flex items-center gap-1 text-sm text-ink-muted">
                                                <CalendarDaysIcon className="size-4" aria-hidden="true" />
                                                {asDateTime(event.start)}
                                            </span>
                                        </span>
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    )}
                </Panel>
                <Panel title={t('Meine Meetups')}>
                    <Combobox
                        placeholder={t('Meetup hinzufügen...')}
                        aria-label={t('Meetup hinzufügen...')}
                        value={null}
                        onValueChange={(id) => {
                            if (id !== null)
                                router.post(meetupsUrl, { selectedMeetupId: id }, { preserveScroll: true });
                        }}
                    >
                        {availableMeetups.map((meetup) => (
                            <Combobox.Option key={meetup.id} value={String(meetup.id)}>
                                <span className="flex items-center gap-2">
                                    <EntityAvatar src={meetup.logo} domain="meetups" className="size-6 rounded-md" />
                                    <span className="font-medium">{meetup.name}</span>
                                    <span
                                        className="text-xs text-ink-muted"
                                        data-testid="dashboard-available-meetup-city"
                                    >
                                        {`- ${meetup.city}`}
                                    </span>
                                </span>
                            </Combobox.Option>
                        ))}
                    </Combobox>
                    {myMeetups.length === 0 ? (
                        <EmptyState
                            compact
                            data-testid="dashboard-no-meetups"
                            action={
                                <Link
                                    href={meetupsList}
                                    className="text-sm font-medium text-accent-content underline underline-offset-4"
                                >
                                    {t('Meetups finden')}
                                </Link>
                            }
                        >
                            {t('Keine Meetups zugeordnet')}
                        </EmptyState>
                    ) : (
                        <ul className="flex flex-col divide-y divide-line">
                            {myMeetups.map((meetup) => (
                                <MyMeetupRow key={meetup.id} meetup={meetup} removeUrl={`${meetupsUrl}/${meetup.id}`} />
                            ))}
                        </ul>
                    )}
                </Panel>
                <Panel title={t('Top Länder')} className="@container">
                    <p className="text-sm text-ink-muted" data-testid="dashboard-top-countries-subtitle">
                        {t('Länder mit den meisten Usern')}
                    </p>
                    {topCountries.length === 0 ? (
                        <EmptyState compact data-testid="dashboard-no-top-countries">
                            {t('Keine Daten verfügbar')}
                        </EmptyState>
                    ) : (
                        <ol className={rankList}>
                            {topCountries.map((country) => (
                                <li key={country.code} className={rankRow}>
                                    <span className={cx(rankLead, 'gap-2')}>
                                        <Flag src={country.flag} code={country.code} />
                                        <Link href={country.url} className={rankName}>
                                            {country.name}
                                        </Link>
                                    </span>
                                    <RankTrend
                                        points={country.sparkline}
                                        label={t('Growth of :name', { name: country.name })}
                                    />
                                    <span className={rankCount} data-testid="dashboard-top-country-members">
                                        {tChoice(':count Nutzer|:count Nutzer', country.user_count)}
                                    </span>
                                    <RankBar value={country.user_count} max={topCountries[0].user_count} />
                                </li>
                            ))}
                        </ol>
                    )}
                </Panel>
                <Panel title={t('Top Meetups')} className="@container">
                    <p className="text-sm text-ink-muted">{t('Meetups mit den meisten Usern')}</p>
                    {topMeetups.length === 0 ? (
                        <EmptyState compact data-testid="dashboard-no-top-meetups">
                            {t('Keine Daten verfügbar')}
                        </EmptyState>
                    ) : (
                        <ol className={rankList}>
                            {topMeetups.map((meetup) => (
                                <li
                                    key={meetup.id}
                                    className={rankRow}
                                    data-testid="dashboard-top-meetup"
                                    data-active={meetup.is_active ? 'true' : 'false'}
                                >
                                    <span className={cx(rankLead, 'gap-3')}>
                                        <EntityAvatar
                                            src={meetup.logo}
                                            domain="meetups"
                                            muted={!meetup.is_active}
                                            className="size-8 rounded-lg"
                                        />
                                        <span className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
                                            <Link href={meetup.url} className={rankName}>
                                                {meetup.name}
                                            </Link>
                                            {meetup.is_active ? null : (
                                                <StatusBadge size="sm" tone="neutral">
                                                    {t('Inaktiv')}
                                                </StatusBadge>
                                            )}
                                        </span>
                                    </span>
                                    <RankTrend
                                        points={meetup.sparkline}
                                        label={t('Growth of :name', { name: meetup.name })}
                                    />
                                    <span className={rankCount}>
                                        {tChoice(':count Nutzer|:count Nutzer', meetup.users_count)}
                                    </span>
                                    <RankBar value={meetup.users_count} max={topMeetups[0].users_count} />
                                </li>
                            ))}
                        </ol>
                    )}
                </Panel>
                <Panel title={t('Aktivitäten')} className="lg:col-span-2">
                    <p className="text-sm text-ink-muted">{t('Neue Meetups und Termine')}</p>
                    {activities.length === 0 ? (
                        <EmptyState compact data-testid="dashboard-no-activities">
                            {t('Keine Aktivitäten')}
                        </EmptyState>
                    ) : (
                        <ul className="flex flex-col divide-y divide-line">
                            {activities.map((activity) => (
                                <ActivityRow key={`${activity.type}-${activity.id}`} activity={activity} now={now} />
                            ))}
                        </ul>
                    )}
                </Panel>
            </div>
        </PublicPage>
    );
}

/*
 * A ranking list: name, the old portal's 12-point growth trend in a fixed 72px slot, and the count right-aligned in
 * tabular figures; under them a 4px bar across the full row on one scale for the whole list (the first row is the
 * longest, as the list is ranked). The bar repeats the number, so it is decorative; the trend is data and carries
 * "Growth of :name". Both are drawn in muted ink, as orange marks only what can be clicked. A row without a trend
 * keeps the empty slot. The rows are subgrids of the list, so trend and count line up across all rows.
 * Below a 26rem panel (container query: the panels sit two abreast from lg) the name takes the whole first line and
 * trend and count share the second, so a name never has to break inside a word to make room for the trend.
 */
const rankList =
    'grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 divide-y divide-line @min-[26rem]:grid-cols-[minmax(0,1fr)_auto_auto]';
const rankRow = 'col-span-full grid grid-cols-subgrid items-center gap-y-2 py-3';
const rankLead = 'col-span-full row-start-1 flex min-w-0 items-center @min-[26rem]:col-span-1';
const rankName = 'min-w-0 font-medium text-ink wrap-break-word';
const rankTrend = 'col-start-1 row-start-2 @min-[26rem]:col-start-2 @min-[26rem]:row-start-1';
const rankCount =
    'col-start-2 row-start-2 text-end text-sm whitespace-nowrap text-ink-muted tabular-nums @min-[26rem]:col-start-3 @min-[26rem]:row-start-1';

function RankTrend({ points, label }: { points: number[]; label: string }) {
    if (points.length < 2) return <span aria-hidden className={cx(rankTrend, 'w-18')} />;
    return <Sparkline points={points} label={label} className={cx(rankTrend, 'h-6 w-18 shrink-0 text-ink-muted')} />;
}

function RankBar({ value, max }: { value: number; max: number }) {
    const share = max > 0 ? Math.max(value / max, 0.01) : 0;
    return (
        <span
            aria-hidden
            className="col-span-full row-start-3 h-1 overflow-hidden rounded-full bg-surface-sunken @min-[26rem]:row-start-2"
        >
            <span className="block h-full rounded-full bg-ink-muted" style={{ width: `${share * 100}%` }} />
        </span>
    );
}

function MyMeetupRow({ meetup, removeUrl }: { meetup: MyMeetup; removeUrl: string }) {
    const { t } = useTranslator();
    const modal = `remove-meetup-${meetup.id}`;

    return (
        <li
            className="flex items-center gap-3 py-3"
            data-testid="dashboard-my-meetup"
            data-active={meetup.is_active ? 'true' : 'false'}
        >
            <EntityAvatar src={meetup.logo} domain="meetups" muted={!meetup.is_active} className="size-10" />
            <span className="flex min-w-0 flex-1 flex-col">
                <Link href={meetup.url} className="truncate font-medium text-ink">
                    {meetup.name}
                </Link>
                <span className="flex items-center gap-1 text-sm text-ink-muted">
                    <Flag src={meetup.flag} code={meetup.country_code} />
                    {meetup.city}
                    {meetup.is_active ? null : (
                        <StatusBadge size="sm" tone="neutral">
                            {t('Inaktiv')}
                        </StatusBadge>
                    )}
                </span>
            </span>
            {meetup.create_event_url !== null ? (
                <Button
                    size="sm"
                    variant="ghost"
                    icon={PlusIcon}
                    href={meetup.create_event_url}
                    aria-label={t('Create date')}
                />
            ) : null}
            {meetup.edit_url !== null ? (
                <Button
                    size="sm"
                    variant="ghost"
                    icon={PencilSquareIcon}
                    href={meetup.edit_url}
                    aria-label={t('Bearbeiten')}
                />
            ) : null}
            <Modal.Trigger name={modal}>
                <Button
                    size="sm"
                    variant="ghost"
                    icon={TrashIcon}
                    aria-label={t('Remove ":name" from your meetups', { name: meetup.name })}
                />
            </Modal.Trigger>
            <Modal name={modal} className="min-w-88">
                <div className="flex flex-col gap-6">
                    <div>
                        <Heading size="lg">{t('Meetup entfernen?')}</Heading>
                        <Text className="mt-2">
                            {`${t('Möchtest du')} "${meetup.name}" ${t('aus deinen Meetups entfernen?')}`}
                            <br />
                            {t('Du kannst es jederzeit wieder hinzufügen.')}
                        </Text>
                    </div>
                    <div className="flex justify-end gap-2">
                        <Modal.Close>
                            <Button variant="ghost">{t('Abbrechen')}</Button>
                        </Modal.Close>
                        <Modal.Close>
                            <Button variant="danger" onClick={() => router.delete(removeUrl, { preserveScroll: true })}>
                                {t('Entfernen')}
                            </Button>
                        </Modal.Close>
                    </div>
                </div>
            </Modal>
        </li>
    );
}

/** Badge over name below 40rem, always, so a short name never sits beside the badge and a long one under it. */
const activityHead = 'flex flex-col items-start gap-1 sm:flex-row sm:flex-wrap sm:items-center sm:gap-x-2';

/**
 * One activity: avatar, a text category badge (the avatar already shows the symbol), the name and a meta line, and the age. Below 40rem
 * the age moves under the text instead of claiming a column the name needs; the name wraps instead of truncating.
 */
function ActivityRow({ activity, now }: { activity: Activity; now: LocalMoment }) {
    const { t, locale } = useTranslator();
    const when = activity.created_at !== null ? fromNow(activity.created_at, now, locale) : null;

    return (
        <li className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 gap-y-1 py-3 sm:grid-cols-[auto_minmax(0,1fr)_auto]">
            <EntityAvatar
                src={activity.logo}
                domain="meetups"
                className="row-span-2 size-10 self-start sm:row-span-1 sm:self-center"
            />
            <span className="flex min-w-0 flex-col gap-1">
                {activity.type === 'meetup' ? (
                    <>
                        <span className={activityHead}>
                            <StatusBadge size="sm" tone="neutral">
                                {t('Neues Meetup')}
                            </StatusBadge>
                            <Link
                                href={activity.url}
                                className="min-w-0 font-medium text-ink wrap-anywhere"
                                data-testid="dashboard-activity-meetup"
                            >
                                {activity.name}
                            </Link>
                        </span>
                        <span className="flex items-center gap-1 text-sm text-ink-muted">
                            <Flag src={activity.flag} code={activity.country_code} />
                            {`${activity.city}, ${activity.country}`}
                        </span>
                    </>
                ) : (
                    <>
                        <span className={activityHead}>
                            <StatusBadge size="sm" tone="neutral">
                                {t('Neuer Termin')}
                            </StatusBadge>
                            <Link href={activity.url} className="min-w-0 font-medium text-ink wrap-anywhere">
                                {activity.meetup_name}
                            </Link>
                        </span>
                        {activity.title ? (
                            <span className="text-sm wrap-anywhere" data-testid="event-title">
                                {activity.title}
                            </span>
                        ) : null}
                        <span
                            className="text-sm text-ink-muted tabular-nums"
                            data-testid="dashboard-activity-event-start"
                        >
                            {asDateTime(activity.start)}
                        </span>
                    </>
                )}
            </span>
            {when !== null ? (
                <span className="col-start-2 text-sm whitespace-nowrap text-ink-muted sm:col-start-auto">{when}</span>
            ) : null}
        </li>
    );
}

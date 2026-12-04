import { Badge, Button, Heading, Modal, Text } from '@fluxui-dev/react';
import { CalendarDaysIcon, PencilSquareIcon, PlusIcon, TrashIcon } from '@fluxui-dev/react/icons';
import { Link, router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { PlateHeader } from '@/components/plate';
import { EmptyState } from '@/components/portal/empty-state';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { Panel } from '@/components/portal/section';
import { Sparkline } from '@/components/portal/sparkline';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime, fromNow } from '@/lib/format';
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
    return (
        <PublicPage seo={seo}>
            <PlateHeader domain="dashboard" title={t('Dashboard')} />
            <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                <Panel title={t('Meine nächsten Meetup Termine')}>
                    {upcomingEvents.length === 0 ? (
                        <EmptyState data-testid="dashboard-no-events">{t('Keine bevorstehenden Termine')}</EmptyState>
                    ) : (
                        <ul className="flex flex-col divide-y divide-line">
                            {upcomingEvents.map((event) => (
                                <li key={event.id}>
                                    <Link href={event.url} className="flex items-center gap-3 py-3">
                                        <EntityAvatar src={event.logo} domain="meetups" />
                                        <span className="flex min-w-0 flex-col">
                                            <span className="truncate font-medium text-ink">{event.meetup_name}</span>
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
                        <EmptyState data-testid="dashboard-no-meetups">{t('Keine Meetups zugeordnet')}</EmptyState>
                    ) : (
                        <ul className="flex flex-col divide-y divide-line">
                            {myMeetups.map((meetup) => (
                                <MyMeetupRow key={meetup.id} meetup={meetup} removeUrl={`${meetupsUrl}/${meetup.id}`} />
                            ))}
                        </ul>
                    )}
                </Panel>
                <Panel title={t('Top Länder')}>
                    <p className="text-sm text-ink-muted" data-testid="dashboard-top-countries-subtitle">
                        {t('Länder mit den meisten Usern')}
                    </p>
                    {topCountries.length === 0 ? (
                        <EmptyState data-testid="dashboard-no-top-countries">{t('Keine Daten verfügbar')}</EmptyState>
                    ) : (
                        <ol className="flex flex-col divide-y divide-line">
                            {topCountries.map((country) => (
                                <li key={country.code} className="flex items-center gap-3 py-2">
                                    <Flag src={country.flag} code={country.code} />
                                    <Link href={country.url} className="min-w-0 flex-1 truncate font-medium text-ink">
                                        {country.name}
                                    </Link>
                                    {country.sparkline.length > 1 ? (
                                        <Sparkline
                                            points={country.sparkline}
                                            label={t('Growth of :name', { name: country.name })}
                                        />
                                    ) : null}
                                    <span
                                        className="text-sm text-ink-muted"
                                        data-testid="dashboard-top-country-members"
                                    >
                                        {tChoice(':count Nutzer|:count Nutzer', country.user_count)}
                                    </span>
                                </li>
                            ))}
                        </ol>
                    )}
                </Panel>
                <Panel title={t('Top Meetups')}>
                    <p className="text-sm text-ink-muted">{t('Meetups mit den meisten Usern')}</p>
                    {topMeetups.length === 0 ? (
                        <EmptyState data-testid="dashboard-no-top-meetups">{t('Keine Daten verfügbar')}</EmptyState>
                    ) : (
                        <ol className="flex flex-col divide-y divide-line">
                            {topMeetups.map((meetup) => (
                                <li
                                    key={meetup.id}
                                    className="flex items-center gap-3 py-2"
                                    data-testid="dashboard-top-meetup"
                                    data-active={meetup.is_active ? 'true' : 'false'}
                                >
                                    <EntityAvatar src={meetup.logo} domain="meetups" muted={!meetup.is_active} />
                                    <Link href={meetup.url} className="min-w-0 flex-1 truncate font-medium text-ink">
                                        {meetup.name}
                                    </Link>
                                    <Sparkline
                                        points={meetup.sparkline}
                                        label={t('Growth of :name', { name: meetup.name })}
                                    />
                                    <span className="text-sm text-ink-muted">
                                        {tChoice(':count Nutzer|:count Nutzer', meetup.users_count)}
                                    </span>
                                </li>
                            ))}
                        </ol>
                    )}
                </Panel>
                <Panel title={t('Aktivitäten')} className="lg:col-span-2">
                    <p className="text-sm text-ink-muted">{t('Neue Meetups und Termine')}</p>
                    {activities.length === 0 ? (
                        <EmptyState data-testid="dashboard-no-activities">{t('Keine Aktivitäten')}</EmptyState>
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

function MyMeetupRow({ meetup, removeUrl }: { meetup: MyMeetup; removeUrl: string }) {
    const { t } = useTranslator();
    const modal = `remove-meetup-${meetup.id}`;

    return (
        <li
            className="flex items-center gap-3 py-3"
            data-testid="dashboard-my-meetup"
            data-active={meetup.is_active ? 'true' : 'false'}
        >
            <EntityAvatar src={meetup.logo} domain="meetups" muted={!meetup.is_active} />
            <span className="flex min-w-0 flex-1 flex-col">
                <Link href={meetup.url} className="truncate font-medium text-ink">
                    {meetup.name}
                </Link>
                <span className="flex items-center gap-1 text-sm text-ink-muted">
                    <Flag src={meetup.flag} code={meetup.country_code} />
                    {meetup.city}
                    {meetup.is_active ? null : (
                        <Badge size="sm" color="zinc">
                            {t('Inaktiv')}
                        </Badge>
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

function ActivityRow({ activity, now }: { activity: Activity; now: LocalMoment }) {
    const { t, locale } = useTranslator();
    const when = activity.created_at !== null ? fromNow(activity.created_at, now, locale) : null;

    return (
        <li className="flex items-center gap-3 py-3">
            <EntityAvatar src={activity.logo} domain="meetups" />
            <span className="flex min-w-0 flex-1 flex-col">
                {activity.type === 'meetup' ? (
                    <>
                        <span className="flex items-center gap-2">
                            <Badge size="sm" color="green">
                                {t('Neues Meetup')}
                            </Badge>
                            <Link
                                href={activity.url}
                                className="truncate font-medium text-ink"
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
                        <span className="flex items-center gap-2">
                            <Badge size="sm" color="blue">
                                {t('Neuer Termin')}
                            </Badge>
                            <Link href={activity.url} className="truncate font-medium text-ink">
                                {activity.meetup_name}
                            </Link>
                        </span>
                        <span className="text-sm text-ink-muted" data-testid="dashboard-activity-event-start">
                            {asDateTime(activity.start)}
                        </span>
                    </>
                )}
            </span>
            {when !== null ? <span className="shrink-0 text-sm text-ink-muted">{when}</span> : null}
        </li>
    );
}

import { Button, Heading, Separator } from '@fluxui-dev/react';
import { CalendarIcon, ClockIcon, MapPinIcon } from '@fluxui-dev/react/icons';

import { StatusBadge } from '@/components/portal/status-badge';
import { asDate, asTime, limit } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import type { MapMeetup } from '@/types/pages/meetups';

import { OsmPlace } from './osm-place';
import { SocialLinks } from './social-links';

/** The old `components/meetup-popup.blade.php`, as React content of a Leaflet popup. */
export function MeetupPopup({ meetup }: { meetup: MapMeetup }) {
    const { t, tChoice } = useTranslator();
    const next = meetup.next_event;

    return (
        <div className="flex flex-col gap-3 text-ink">
            <div className="flex items-start justify-between gap-2">
                <Heading level={2} size="lg" className="min-w-0 wrap-anywhere">
                    {meetup.name}
                </Heading>
                {meetup.is_active ? null : (
                    <StatusBadge tone="neutral" size="sm">
                        {t('Inaktiv')}
                    </StatusBadge>
                )}
            </div>
            {meetup.last_event_at ? (
                <p className="m-0 text-sm text-ink-muted">
                    {t('Letztes Event')}: {asDate(meetup.last_event_at)}
                </p>
            ) : null}
            {meetup.intro ? <p className="m-0 text-sm">{limit(meetup.intro, 100)}</p> : null}

            {next ? (
                <>
                    <Separator variant="subtle" />
                    <div className="flex flex-col gap-1 text-sm">
                        <p className="m-0 font-semibold">{t('Nächster Termin')}</p>
                        {next.title ? (
                            <p className="m-0 font-medium wrap-anywhere" data-testid="event-title">
                                {next.title}
                            </p>
                        ) : null}
                        <p className="m-0 flex items-center gap-2 font-mono font-semibold tabular-nums">
                            <CalendarIcon variant="micro" className="size-4 shrink-0" />
                            {asDate(next.start)}
                        </p>
                        <p className="m-0 flex items-center gap-2 font-mono font-semibold tabular-nums">
                            <ClockIcon variant="micro" className="size-4 shrink-0" />
                            {t(':time Uhr', { time: asTime(next.start) })}
                        </p>
                        {next.osm_name || next.location ? (
                            <div className="flex items-start gap-2">
                                <MapPinIcon variant="micro" className="mt-0.5 size-4 shrink-0" />
                                <OsmPlace place={next} showAddress />
                            </div>
                        ) : null}
                        <p className="m-0 mt-1 text-ink-muted">
                            {tChoice(':count Zusage|:count Zusagen', next.attendees)} ·{' '}
                            {tChoice(':count Vielleicht|:count Vielleicht', next.might_attendees)}
                        </p>
                    </div>
                </>
            ) : null}

            <SocialLinks links={meetup} meetupName={meetup.name} />

            <div className="flex flex-wrap gap-2">
                <Button href={meetup.url} size="sm" variant="primary">
                    {t('Details')}
                </Button>
                {next ? (
                    <Button href={next.url} size="sm" variant="primary">
                        {t('Nächster Termin')}
                    </Button>
                ) : null}
            </div>
        </div>
    );
}

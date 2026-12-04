import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';
import type { LocalMoment } from '@/types/pages/shared';

/** The short weekday or month name in the locale, without the period some locales end it with (`Mo.`, `Jan.`). */
function shortName(date: Date, locale: string, part: 'weekday' | 'month') {
    return new Intl.DateTimeFormat(locale, { [part]: 'short', timeZone: 'UTC' }).format(date).replace(/\.$/, '');
}

/**
 * A torn-off calendar leaf: weekday, day, month and year of a local moment on the solid raised surface, its top edge
 * a 2px line of the one accent, Bitcoin orange. It is the visible date of a card, year included, because a series
 * repeats the same day and month across years. It is `aria-hidden`: the card's heading carries the same date as text
 * (`EventCard`'s `date`), so a screen reader hears it once. The parts come from the ISO string of the moment, so the
 * leaf shows the event's own local day, never the reader's; the names are the locale's short ones.
 */
export function CalendarLeaf({ moment, className }: { moment: LocalMoment; className?: string }) {
    const { locale } = useTranslator();
    const [year, month, day] = moment.iso.slice(0, 10).split('-').map(Number);
    const date = new Date(Date.UTC(year, month - 1, day));

    return (
        <span
            aria-hidden
            className={cx(
                'flex w-16 shrink-0 flex-col overflow-hidden rounded-xl border-t-2 border-accent bg-surface-raised text-center shadow-raised ring-1 ring-line',
                className,
            )}
        >
            <span className="pt-1.5 font-mono text-xs font-semibold text-ink-muted">
                {shortName(date, locale, 'weekday')}
            </span>
            <span className="font-mono text-2xl leading-none font-bold text-ink tabular-nums">{day}</span>
            <span className="pt-1 font-mono text-xs font-semibold text-ink-muted">
                {shortName(date, locale, 'month')}
            </span>
            <span className="pb-2 font-mono text-xs font-semibold text-ink-muted tabular-nums">{year}</span>
        </span>
    );
}

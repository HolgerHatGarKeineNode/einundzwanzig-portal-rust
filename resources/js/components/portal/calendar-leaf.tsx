import { type Domain, plateClass, plates } from '@/design/plates';
import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';
import type { LocalMoment } from '@/types/pages/shared';

/** The short weekday or month name in the locale, without the period some locales end it with (`Mo.`, `Jan.`). */
function shortName(date: Date, locale: string, part: 'weekday' | 'month') {
    return new Intl.DateTimeFormat(locale, { [part]: 'short', timeZone: 'UTC' }).format(date).replace(/\.$/, '');
}

/**
 * A torn-off calendar leaf: weekday, day and month of a local moment, set on the solid raised surface with the
 * domain's gradient as its binding strip. Decorative, because the full date always stands in text beside it.
 * The parts come from the ISO string of the moment, so the leaf shows the event's own local day, never the reader's;
 * the names are the locale's short ones.
 */
export function CalendarLeaf({
    moment,
    domain,
    className,
}: {
    moment: LocalMoment;
    domain: Domain;
    className?: string;
}) {
    const { locale } = useTranslator();
    const [year, month, day] = moment.iso.slice(0, 10).split('-').map(Number);
    const date = new Date(Date.UTC(year, month - 1, day));

    return (
        <span
            aria-hidden
            className={cx(
                'flex w-16 shrink-0 flex-col overflow-hidden rounded-xl bg-surface-raised text-center shadow-plate ring-1 ring-line',
                className,
            )}
        >
            <span className={cx('plate plate-across h-2', plateClass[plates[domain].plate])} />
            <span className="pt-1 font-mono text-xs font-semibold text-ink-muted">
                {shortName(date, locale, 'weekday')}
            </span>
            <span className="font-mono text-2xl leading-none font-bold text-ink tabular-nums">{day}</span>
            <span className="pt-1 pb-2 font-mono text-xs font-semibold text-ink-muted">
                {shortName(date, locale, 'month')}
            </span>
        </span>
    );
}

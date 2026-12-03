import { type Domain, plateClass, plates } from '@/design/plates';
import { cx } from '@/lib/cx';
import type { LocalMoment } from '@/types/pages/shared';

const months = ['Jan', 'Feb', 'Mär', 'Apr', 'Mai', 'Jun', 'Jul', 'Aug', 'Sep', 'Okt', 'Nov', 'Dez'];
const weekdays = ['So', 'Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa'];

/**
 * A torn-off calendar leaf: weekday, day and month of a local moment, set on the solid raised surface with the
 * domain's gradient as its binding strip. Decorative, because the full date always stands in text beside it.
 * The parts come from the ISO string of the moment, so the leaf shows the event's own local day, never the reader's.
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
    const [year, month, day] = moment.iso.slice(0, 10).split('-').map(Number);
    const weekday = weekdays[new Date(Date.UTC(year, month - 1, day)).getUTCDay()];

    return (
        <span
            aria-hidden
            className={cx(
                'flex w-16 shrink-0 flex-col overflow-hidden rounded-xl bg-surface-raised text-center shadow-plate ring-1 ring-line',
                className,
            )}
        >
            <span className={cx('plate plate-across h-2', plateClass[plates[domain].plate])} />
            <span className="pt-1 font-mono text-xs font-semibold text-ink-muted">{weekday}</span>
            <span className="font-mono text-2xl leading-none font-bold text-ink tabular-nums">{day}</span>
            <span className="pt-1 pb-2 font-mono text-xs font-semibold text-ink-muted">{months[month - 1]}</span>
        </span>
    );
}

import { Heading } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

import { CalendarLeaf } from '@/components/portal/calendar-leaf';
import type { LocalMoment } from '@/types/pages/shared';

type Props = {
    start: LocalMoment;
    /** The date as text, first in the card's h3 for screen readers; the leaf shows the same date, year included, to the eye. */
    date: string;
    /** The visible part of the h3, beside the leaf: the time. */
    title: ReactNode;
    /** Beside the title, such as the "Serie" badge. */
    tag?: ReactNode;
    children: ReactNode;
    actions: ReactNode;
};

/**
 * A date as a card, shared by meetup and course dates: the calendar leaf with the time and the tag beside it, then the
 * facts and the actions, all on the solid raised surface. The leaf shows the full date (weekday, day, month, year),
 * so it is not printed a second time; it stays in the heading for screen readers. On hover or focus the edge steps up one line strength.
 */
export function EventCard({ start, date, title, tag, children, actions }: Props) {
    return (
        <article className="group flex w-full flex-col overflow-hidden rounded-card border border-line bg-surface-raised transition-[border-color,box-shadow] duration-(--duration-base) ease-(--ease-out-quart) focus-within:border-line-strong hover:border-line-strong hover:shadow-raised">
            <div className="flex items-end gap-4 px-5 pt-5">
                <CalendarLeaf moment={start} />
                <div className="flex min-w-0 flex-wrap items-center gap-2 pb-1">
                    <Heading level={3} size="lg" className="font-mono text-lg font-bold tabular-nums">
                        <span className="sr-only">{date}, </span>
                        {title}
                    </Heading>
                    {tag}
                </div>
            </div>
            <div className="flex flex-1 flex-col gap-3 p-5 pt-4">{children}</div>
            <div className="flex flex-wrap gap-2 border-t border-line px-5 py-4">{actions}</div>
        </article>
    );
}

/**
 * The list the cards sit in: as many 17rem+ columns as fit (auto-fill), so a lone card keeps a card's width instead
 * of stretching to 900px, and a full row of dates never leaves a hole in the middle.
 */
export const eventGrid = 'grid gap-4 [grid-template-columns:repeat(auto-fill,minmax(min(100%,17rem),1fr))]';

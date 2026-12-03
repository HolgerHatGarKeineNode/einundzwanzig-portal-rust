import { Heading } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

import { CalendarLeaf } from '@/components/portal/calendar-leaf';
import { type Domain, plateClass, plates } from '@/design/plates';
import { cx } from '@/lib/cx';
import type { LocalMoment } from '@/types/pages/shared';

type Props = {
    domain: Domain;
    start: LocalMoment;
    /** The date as text: the card's h3, which the leaf only illustrates. */
    title: ReactNode;
    /** Beside the title, such as the "Serie" badge. */
    tag?: ReactNode;
    children: ReactNode;
    actions: ReactNode;
};

/**
 * A date as a card, shared by meetup and course dates. The domain's gradient is the card's cover; the calendar
 * leaf hangs from it onto the solid card, and everything readable sits on that solid surface. The colour travels
 * when the card is hovered or holds focus, and the edge steps up one line strength; nothing moves.
 */
export function EventCard({ domain, start, title, tag, children, actions }: Props) {
    return (
        <article className="group flex w-full flex-col overflow-hidden rounded-plate border border-line bg-surface-raised transition-[border-color,box-shadow] duration-(--duration-base) ease-(--ease-out-quart) focus-within:border-line-strong hover:border-line-strong hover:shadow-plate">
            <div aria-hidden className={cx('plate plate-across plate-live h-16', plateClass[plates[domain].plate])} />
            <div className="-mt-10 flex items-end gap-4 px-5">
                <CalendarLeaf moment={start} domain={domain} />
                <div className="flex min-w-0 flex-wrap items-center gap-2 pb-1">
                    <Heading level={3} size="lg" className="font-mono text-lg font-bold tabular-nums">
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

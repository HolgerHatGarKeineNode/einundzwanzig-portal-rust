import { Heading } from '@fluxui-dev/react';
import type { ComponentPropsWithoutRef, ReactNode } from 'react';

import { cx } from '@/lib/cx';

type Props = Omit<ComponentPropsWithoutRef<'section'>, 'title'> & {
    title: ReactNode;
    actions?: ReactNode;
};

/** A page section with its h2 (24px) and actions on the same line: the second of the three heading steps. */
export function Section({ title, actions, className, children, ...props }: Props) {
    return (
        <section className={cx('flex flex-col gap-4', className)} {...props}>
            <div className="flex flex-wrap items-center justify-between gap-3">
                <Heading level={2} size="xl" className="font-display text-2xl font-bold tracking-display">
                    {title}
                </Heading>
                {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
            </div>
            {children}
        </section>
    );
}

/** A raised panel with an h3 (18px), for side columns and grouped facts. */
export function Panel({ title, children, className, level = 3, ...props }: Omit<Props, 'actions'> & { level?: 2 | 3 }) {
    return (
        <section
            className={cx('flex flex-col gap-4 rounded-plate border border-line bg-surface-raised p-6', className)}
            {...props}
        >
            <Heading level={level} size="lg" className="text-lg font-bold">
                {title}
            </Heading>
            {children}
        </section>
    );
}

/**
 * Detail pages (meetup, course, event, service): the reading column beside a sticky side column, so the facts and
 * links stay in view while the column next to them scrolls, instead of ending early above an empty right half.
 */
export const detailGrid =
    'grid items-start gap-8 lg:grid-cols-[minmax(0,1fr)_20rem] 2xl:grid-cols-[minmax(0,1fr)_22rem]';
export const detailAside = 'flex min-w-0 flex-col gap-4 lg:sticky lg:top-8';

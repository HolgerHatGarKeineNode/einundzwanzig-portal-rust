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
                <Heading level={2} size="xl" className="font-display text-2xl font-bold">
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
            className={cx(
                'flex flex-col gap-3 rounded-plate border border-line bg-surface-raised p-4 sm:p-6',
                className,
            )}
            {...props}
        >
            <Heading level={level} size="lg" className="text-lg font-semibold">
                {title}
            </Heading>
            {children}
        </section>
    );
}

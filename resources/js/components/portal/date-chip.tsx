import { CalendarIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';

type Props = {
    children: ReactNode;
    href?: string;
    'aria-label'?: string;
    className?: string;
};

/**
 * The next date, the thing a visitor came for: a calendar icon and the date in Inconsolata on the sunken surface.
 * As a link the chip steps up a surface on hover and keyboard focus.
 */
export function DateChip({ children, href, className, ...props }: Props) {
    const chip = cx(
        'inline-flex min-h-8 items-center gap-2 rounded-lg bg-surface-sunken py-1 ps-2 pe-3 font-mono text-sm font-semibold whitespace-nowrap text-ink tabular-nums',
        href &&
            'transition-colors duration-(--duration-quick) ease-(--ease-out-quart) hover:bg-line focus-visible:bg-line',
        className,
    );
    const icon = <CalendarIcon variant="micro" aria-hidden className="size-4 shrink-0 text-ink-muted" />;

    return href ? (
        <Link href={href} className={chip} {...props}>
            {icon}
            {children}
        </Link>
    ) : (
        <span className={chip}>
            {icon}
            {children}
        </span>
    );
}

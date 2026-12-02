import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { type Domain, plateClass, plates } from '@/design/plates';
import { cx } from '@/lib/cx';

type Props = {
    domain: Domain;
    children: ReactNode;
    href?: string;
    'aria-label'?: string;
    className?: string;
};

/**
 * The next date, the thing a visitor came for: set in Inconsolata on a scrim, framed by the domain's plate. As a
 * link the plate's texture slides on hover and keyboard focus, so the date answers before it is clicked.
 */
export function DateChip({ domain, children, href, className, ...props }: Props) {
    const frame = cx(
        'plate inline-flex rounded-lg p-1 [--tx-size:8px]',
        plateClass[plates[domain].plate],
        href && 'plate-live',
        className,
    );
    const label = (
        <span className="plate-scrim rounded-md px-2 py-1 font-mono text-sm font-semibold whitespace-nowrap text-ink tabular-nums">
            {children}
        </span>
    );

    return href ? (
        <Link href={href} className={frame} {...props}>
            {label}
        </Link>
    ) : (
        <span className={frame}>{label}</span>
    );
}

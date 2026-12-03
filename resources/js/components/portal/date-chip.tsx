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
 * The next date, the thing a visitor came for: Inconsolata on the sunken surface, keyed by a swatch of the domain's
 * gradient. As a link the swatch's colour travels and the chip steps up a surface on hover and keyboard focus.
 */
export function DateChip({ domain, children, href, className, ...props }: Props) {
    const chip = cx(
        'group inline-flex min-h-8 items-center gap-2 rounded-lg bg-surface-sunken py-1 ps-1 pe-3 font-mono text-sm font-semibold whitespace-nowrap text-ink tabular-nums',
        href &&
            'transition-colors duration-(--duration-quick) ease-(--ease-out-quart) hover:bg-line focus-visible:bg-line',
        className,
    );
    const swatch = (
        <span
            aria-hidden
            className={cx('plate plate-live size-6 shrink-0 rounded-md', plateClass[plates[domain].plate])}
        />
    );

    return href ? (
        <Link href={href} className={chip} {...props}>
            {swatch}
            {children}
        </Link>
    ) : (
        <span className={chip}>
            {swatch}
            {children}
        </span>
    );
}

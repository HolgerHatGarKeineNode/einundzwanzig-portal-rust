import { cx } from '@/lib/cx';

/**
 * The portal's mark, drawn in code: "21" on Bitcoin orange. The country logos of the old portal come with the
 * localisation work; until then this stands in for `<x-app-logo-icon>`.
 */
export function AppMark({ className }: { className?: string }) {
    return (
        <span
            aria-hidden
            className={cx(
                'inline-flex size-8 items-center justify-center rounded-md bg-accent font-display text-base leading-none font-bold text-accent-foreground',
                className,
            )}
        >
            21
        </span>
    );
}

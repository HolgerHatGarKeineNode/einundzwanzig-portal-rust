import { Fieldset as BaseFieldset } from '@base-ui/react/fieldset';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';

/**
 * Stand-in for `<flux:fieldset>`; a real `<fieldset>`, so `disabled` reaches every control inside. `panel` makes a
 * top-level form group a raised panel (DESIGN.md §4), so a long form reads as a few cards, not one field list.
 */
export function Fieldset({
    disabled,
    panel = false,
    className,
    children,
}: {
    disabled?: boolean;
    panel?: boolean;
    className?: string;
    children: ReactNode;
}) {
    return (
        <BaseFieldset.Root
            disabled={disabled}
            className={cx(
                'm-0 min-w-0',
                panel ? 'rounded-plate border border-line bg-surface-raised p-6 sm:p-8' : 'border-0 p-0',
                className,
            )}
        >
            {children}
        </BaseFieldset.Root>
    );
}

/**
 * Stand-in for `<flux:legend>`. `level={2}` renders the legend as the page's section h2 (Section's 24px step); the
 * fieldset keeps its accessible name from it either way.
 */
export function Legend({ level, className, children }: { level?: 2; className?: string; children: ReactNode }) {
    return level === 2 ? (
        <BaseFieldset.Legend
            render={<h2 />}
            className={cx('font-display text-2xl font-bold tracking-display text-ink', className)}
        >
            {children}
        </BaseFieldset.Legend>
    ) : (
        <BaseFieldset.Legend className={cx('font-display text-lg font-bold text-ink', className)}>
            {children}
        </BaseFieldset.Legend>
    );
}

/** A form panel's two-column field grid; a lone last field takes the whole row instead of leaving half of it empty. */
export const formGrid = 'grid grid-cols-1 gap-6 lg:grid-cols-2 lg:[&>:last-child:nth-child(odd)]:col-span-2';

/**
 * A raised form panel without a fieldset, for groups that hold no editable control ("Systeminformationen": read-only
 * values). A fieldset there would announce a group of inputs that cannot be filled in.
 */
export function FormPanel({ title, children }: { title: ReactNode; children: ReactNode }) {
    return (
        <section className="flex flex-col gap-6 rounded-plate border border-line bg-surface-raised p-6 sm:p-8">
            <h2 className="font-display text-2xl font-bold tracking-display text-ink">{title}</h2>
            {children}
        </section>
    );
}

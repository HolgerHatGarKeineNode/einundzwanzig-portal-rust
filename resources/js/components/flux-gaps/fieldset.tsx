import { Fieldset as BaseFieldset } from '@base-ui/react/fieldset';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';

/** Stand-in for `<flux:fieldset>`; a real `<fieldset>`, so `disabled` reaches every control inside. */
export function Fieldset({
    disabled,
    className,
    children,
}: {
    disabled?: boolean;
    className?: string;
    children: ReactNode;
}) {
    return (
        <BaseFieldset.Root disabled={disabled} className={cx('m-0 min-w-0 border-0 p-0', className)}>
            {children}
        </BaseFieldset.Root>
    );
}

/** Stand-in for `<flux:legend>`. */
export function Legend({ className, children }: { className?: string; children: ReactNode }) {
    return (
        <BaseFieldset.Legend className={cx('font-display text-lg font-bold text-ink', className)}>
            {children}
        </BaseFieldset.Legend>
    );
}

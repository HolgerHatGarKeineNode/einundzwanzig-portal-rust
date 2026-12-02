import { serviceType, serviceTypeSwatch } from '@/lib/service-types';
import { cx } from '@/lib/cx';
import type { ServiceType } from '@/types/pages/services';

/** A service type: its swatch and its label, in ink. */
export function ServiceTypeLabel({ type, className }: { type: ServiceType; className?: string }) {
    const { label, color } = serviceType(type);

    return (
        <span
            className={cx('inline-flex items-center gap-2 text-sm font-medium whitespace-nowrap text-ink', className)}
        >
            <span
                aria-hidden
                className={cx('size-2.5 shrink-0 rounded-full', serviceTypeSwatch[color] ?? 'bg-zinc-500')}
            />
            {label}
        </span>
    );
}

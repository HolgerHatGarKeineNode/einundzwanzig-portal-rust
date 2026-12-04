import { serviceType } from '@/lib/service-types';
import { cx } from '@/lib/cx';
import type { ServiceType } from '@/types/pages/services';

/** A service type: its label, in ink. */
export function ServiceTypeLabel({ type, className }: { type: ServiceType; className?: string }) {
    const { label } = serviceType(type);

    return (
        <span
            className={cx('inline-flex items-center gap-2 text-sm font-medium whitespace-nowrap text-ink', className)}
        >
            {label}
        </span>
    );
}

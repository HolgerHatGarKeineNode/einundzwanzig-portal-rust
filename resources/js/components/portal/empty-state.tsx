import type { ReactNode } from 'react';

import { Plate } from '@/components/plate';

/** An empty list or section: the moon-haze plate as a quiet band, the message on its scrim. */
export function EmptyState({
    children,
    action,
    ...props
}: {
    children: ReactNode;
    action?: ReactNode;
    'data-testid'?: string;
}) {
    return (
        <Plate domain="empty" across className="rounded-plate p-3 sm:p-4" {...props}>
            <div className="plate-scrim flex flex-col items-start gap-3 p-4 sm:flex-row sm:items-center sm:justify-between">
                <div className="text-ink">{children}</div>
                {action}
            </div>
        </Plate>
    );
}

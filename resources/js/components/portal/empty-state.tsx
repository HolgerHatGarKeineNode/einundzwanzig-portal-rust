import { Button } from '@fluxui-dev/react';
import { XMarkIcon } from '@fluxui-dev/react/icons';
import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Plate } from '@/components/plate';
import { useTranslator } from '@/lib/translation';

/**
 * An empty list or section. A full, centred card in the slot the list would fill, so the page never ends on a short
 * strip and a blank screen: a 112px moon-haze tile with a whole moon in it (nothing on tonight; a cropped disc read as
 * a broken avatar), the message, and the one way forward.
 */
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
        <div
            className="flex flex-col items-center gap-6 rounded-plate border border-line bg-surface-raised px-6 py-12 text-center sm:px-8 sm:py-16"
            {...props}
        >
            <Plate domain="empty" className="grid size-28 shrink-0 place-items-center rounded-3xl">
                <span className="size-12 rounded-full bg-surface-raised/90 shadow-plate" />
            </Plate>
            <div className="flex max-w-prose min-w-0 flex-col gap-1 text-ink">{children}</div>
            {action ? <div className="flex flex-wrap justify-center gap-2">{action}</div> : null}
        </div>
    );
}

/** The way out of an empty search: the same list, without the query string. */
export function ResetSearch() {
    const { t } = useTranslator();
    const { url } = usePage();

    return (
        <Button href={url.split('?')[0]} variant="filled" icon={XMarkIcon}>
            {t('Reset search')}
        </Button>
    );
}

import { Button, type IconComponent } from '@fluxui-dev/react';
import { InboxIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { useTranslator } from '@/lib/translation';

/**
 * An empty list or section. A full, centred card in the slot the list would fill, so the page never ends on a short
 * strip and a blank screen: a 40px icon in muted ink (an empty inbox unless the caller names a better one), the
 * message, and the one way forward.
 *
 * `compact` is the same message inside a panel that already frames it (the dashboard cards): one row with a 24px icon,
 * no second card around it, the way forward as a link beside the text.
 */
export function EmptyState({
    children,
    action,
    compact = false,
    icon: Icon = InboxIcon,
    ...props
}: {
    children: ReactNode;
    action?: ReactNode;
    compact?: boolean;
    icon?: IconComponent;
    'data-testid'?: string;
}) {
    if (compact) {
        return (
            <div className="flex items-center gap-4 rounded-xl bg-surface-sunken px-4 py-4" {...props}>
                <Icon aria-hidden className="size-6 shrink-0 text-ink-muted" />
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <span className="text-ink">{children}</span>
                    {action}
                </div>
            </div>
        );
    }

    return (
        <div
            className="flex flex-col items-center gap-6 rounded-card border border-line bg-surface-raised px-6 py-12 text-center sm:px-8 sm:py-16"
            {...props}
        >
            <Icon aria-hidden className="size-10 shrink-0 text-ink-muted" />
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

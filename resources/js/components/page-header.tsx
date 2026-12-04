import { Heading, Text } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

import { type Domain, domainIcons } from '@/design/domains';
import { cx } from '@/lib/cx';

type PageHeaderProps = {
    title: ReactNode;
    description?: ReactNode;
    actions?: ReactNode;
    /** A create/edit form: the title steps down to 36px, as a form is a task inside a section, not a section. */
    form?: boolean;
};

/**
 * The page title, on the page surface itself, as einundzwanzig.space sets it: no card around it. Title and the one
 * line on what the page holds on the left, the page's actions in the same row on the right, aligned to the title's
 * baseline; below 640px the actions follow underneath.
 */
export function PageHeader({ title, description, actions, form = false }: PageHeaderProps) {
    return (
        <header className={titleRow}>
            <div className="flex min-w-0 flex-col gap-2">
                <Heading
                    level={1}
                    size="xl"
                    className={cx(
                        'font-display text-3xl leading-display font-bold tracking-display wrap-anywhere sm:text-4xl',
                        !form && 'lg:text-5xl',
                    )}
                >
                    {title}
                </Heading>
                {description ? (
                    <Text size="lg" className="max-w-prose text-ink-muted">
                        {description}
                    </Text>
                ) : null}
            </div>
            {actions ? <div className={titleActions}>{actions}</div> : null}
        </header>
    );
}

/** The row a page or record title shares with its actions (PageHeader, IdentityBand, the event page). */
export const titleRow = 'flex min-w-0 flex-col gap-4 sm:flex-row sm:items-baseline sm:justify-between sm:gap-8';

/** The actions' end of the title row: right-aligned, wrapping when there are several. */
export const titleActions = 'flex flex-wrap gap-2 sm:shrink-0 sm:justify-end';

/** A framed content box (the docs and assistant heads, the services intro): one raised card. */
export const bandFrame = 'min-w-0 rounded-card border border-line bg-surface-raised';

/**
 * A domain's icon before a heading or inside a badge: the symbol the domain's sidebar link carries. Muted ink
 * (7.57:1 light, 10.19:1 dark on the sunken well, check-contrast); decorative, as the heading names it.
 */
export function DomainIcon({
    domain,
    small = false,
}: {
    domain: Domain;
    /** 16px, for a badge or a small heading. */ small?: boolean;
}) {
    const Icon = domainIcons[domain];
    return (
        <Icon
            variant={small ? 'micro' : 'mini'}
            aria-hidden
            className={cx('shrink-0 text-ink-muted', small ? 'size-4' : 'size-5')}
        />
    );
}

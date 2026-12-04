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
 * The page title band: title, one line on what the page holds, and its actions on the solid raised surface. Nothing
 * decorative beside it; the sidebar's icon already names the section.
 */
export function PageHeader({ title, description, actions, form = false }: PageHeaderProps) {
    return (
        <header className={cx(bandFrame, 'flex flex-col justify-center gap-5 p-6 sm:p-8 lg:px-10')}>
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
            {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
        </header>
    );
}

/** The frame of every title band (PageHeader, IdentityBand, the detail and docs heads): one raised card. */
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

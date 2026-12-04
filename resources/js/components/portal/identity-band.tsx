import { Heading, Text } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

import { titleActions, titleRow } from '@/components/page-header';
import { cx } from '@/lib/cx';

type Props = {
    avatar: ReactNode;
    title: ReactNode;
    subtitle?: ReactNode;
    actions?: ReactNode;
    /** Heading level of the title; 1 on a record's own page. */
    level?: 1 | 2;
};

/**
 * The detail template's title: the record's logo, name and subtitle on the page surface, its actions in the same row
 * on the right, as in PageHeader. It is the PageHeader of a record, with room for the logo the old pages led with.
 */
export function IdentityBand({ avatar, title, subtitle, actions, level = 1 }: Props) {
    return (
        <header className={cx(titleRow, 'sm:items-center')}>
            <div className="flex min-w-0 flex-col gap-4 sm:flex-row sm:items-center sm:gap-6">
                {avatar}
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <Heading
                        level={level}
                        size="xl"
                        className="font-display text-3xl leading-display font-bold tracking-display wrap-anywhere sm:text-4xl lg:text-5xl"
                    >
                        {title}
                    </Heading>
                    {subtitle ? (
                        <Text size="lg" className="text-ink-muted">
                            {subtitle}
                        </Text>
                    ) : null}
                </div>
            </div>
            {actions ? <div className={titleActions}>{actions}</div> : null}
        </header>
    );
}

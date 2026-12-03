import { Heading, Text } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

import { bandFrame, ColourPanel } from '@/components/plate';
import type { Domain } from '@/design/plates';

type Props = {
    domain: Domain;
    avatar: ReactNode;
    title: ReactNode;
    subtitle?: ReactNode;
    actions?: ReactNode;
    /** Heading level of the title; 1 on a record's own page. */
    level?: 1 | 2;
};

/**
 * The detail template's identity band: the record's logo and name on the raised surface, the domain's gradient as
 * the colour panel beside them. It is the PlateHeader of a record, with room for the logo the old pages led with.
 */
export function IdentityBand({ domain, avatar, title, subtitle, actions, level = 1 }: Props) {
    return (
        <header className={bandFrame}>
            <ColourPanel domain={domain} />
            <div className="flex min-w-0 flex-col gap-6 p-6 sm:p-8 lg:px-10">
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
                {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
            </div>
        </header>
    );
}

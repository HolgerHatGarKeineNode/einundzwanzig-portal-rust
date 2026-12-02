import { Heading, Text } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

import { type Domain, plateClass, plates } from '@/design/plates';
import { cx } from '@/lib/cx';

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
 * The detail template's identity band: the record's logo and name on a scrim, on the domain's plate. It is the
 * PlateHeader of a record, with room for the logo the old landing pages led with.
 */
export function IdentityBand({ domain, avatar, title, subtitle, actions, level = 1 }: Props) {
    return (
        <header
            className={cx(
                'plate plate-across rounded-plate p-3 pt-12 shadow-plate sm:p-4 sm:pt-20',
                plateClass[plates[domain].plate],
            )}
        >
            <div className="plate-scrim flex flex-col gap-4 p-4 sm:flex-row sm:items-center sm:p-6">
                {avatar}
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <Heading
                        level={level}
                        size="xl"
                        className="font-display text-3xl font-bold tracking-tight wrap-anywhere"
                    >
                        {title}
                    </Heading>
                    {subtitle ? (
                        <Text size="lg" className="text-ink-muted">
                            {subtitle}
                        </Text>
                    ) : null}
                </div>
                {actions ? <div className="flex flex-wrap gap-2 sm:justify-end">{actions}</div> : null}
            </div>
        </header>
    );
}

import { Heading, Text } from '@fluxui-dev/react';
import type { ComponentPropsWithRef, ReactNode } from 'react';

import { type Domain, plateClass, plates, type TextureClass } from '@/design/plates';
import { cx } from '@/lib/cx';

type PlateProps = ComponentPropsWithRef<'div'> & {
    domain: Domain;
    /** Swap in another texture on this domain's gradient. */
    texture?: TextureClass;
    /** Run the gradient left to right; wide, short bands read better that way. */
    across?: boolean;
    /** Slide the texture on hover and keyboard focus, for plates inside links and cards. */
    live?: boolean;
};

/** A textured gradient. Decorative by default: it carries no text of its own and is hidden from assistive tech. */
export function Plate({ domain, texture, across, live, className, children, ...props }: PlateProps) {
    return (
        <div
            aria-hidden={children ? undefined : true}
            className={cx(
                'plate',
                plateClass[plates[domain].plate],
                texture,
                across && 'plate-across',
                live && 'plate-live',
                className,
            )}
            {...props}
        >
            {children}
        </div>
    );
}

type PlateHeaderProps = {
    domain: Domain;
    title: ReactNode;
    description?: ReactNode;
    actions?: ReactNode;
};

/** The page title band: the domain's plate, with the title on a scrim so its contrast never depends on the plate. */
export function PlateHeader({ domain, title, description, actions }: PlateHeaderProps) {
    return (
        <header
            className={cx(
                'plate plate-across',
                plateClass[plates[domain].plate],
                'flex min-h-40 items-end rounded-plate p-3 pt-16 shadow-plate sm:p-4 sm:pt-24',
            )}
        >
            <div className="plate-scrim flex w-full max-w-2xl flex-col gap-4 p-4 sm:p-6">
                <div className="flex min-w-0 flex-col gap-1">
                    <Heading level={1} size="xl" className="font-display text-3xl font-bold tracking-tight">
                        {title}
                    </Heading>
                    {description ? (
                        <Text size="lg" className="max-w-prose text-ink-muted">
                            {description}
                        </Text>
                    ) : null}
                </div>
                {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
            </div>
        </header>
    );
}

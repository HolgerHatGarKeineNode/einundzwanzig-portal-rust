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
    /** A create/edit form: the title steps down to 36px, as a form is a task inside a section, not a section. */
    form?: boolean;
};

/**
 * The page title band. The title sits on the solid raised surface; the domain's gradient is a colour panel beside
 * it (on top below 768px) that fades into the surface instead of framing the text. No text ever touches the
 * gradient, so its contrast is the surface's, checked in both modes by check-contrast.mjs.
 */
export function PlateHeader({ domain, title, description, actions, form = false }: PlateHeaderProps) {
    return (
        <header className={bandFrame}>
            <ColourPanel domain={domain} />
            <div className="flex min-w-0 flex-col justify-center gap-5 p-6 sm:p-8 lg:px-10">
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
            </div>
        </header>
    );
}

/** The frame PlateHeader and IdentityBand share: a raised card, colour panel first in the DOM, last on screen. */
export const bandFrame =
    'relative isolate grid overflow-hidden rounded-plate border border-line bg-surface-raised md:min-h-36 md:grid-cols-[minmax(0,1fr)_minmax(12rem,40%)]';

/** The gradient half of a title band: a fade-in colour field, decorative. */
export function ColourPanel({ domain, className }: { domain: Domain; className?: string }) {
    return (
        <div
            aria-hidden
            className={cx(
                'plate plate-across plate-feather h-20 sm:h-24 md:order-last md:h-auto',
                plateClass[plates[domain].plate],
                className,
            )}
        />
    );
}

/** A 16px chip of a domain's plate before a heading: the colour key of a block, in place of a coloured rim. */
export function PlateSwatch({ domain, className }: { domain: Domain; className?: string }) {
    return <Plate domain={domain} className={cx('size-4 shrink-0 rounded-sm', className)} />;
}

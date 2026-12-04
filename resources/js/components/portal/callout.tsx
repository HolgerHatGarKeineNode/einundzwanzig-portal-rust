import { Callout as FluxCallout, type CalloutProps } from '@fluxui-dev/react';

import { cx } from '@/lib/cx';

/** The status roles for Flux's status variants; the classes live in portal.css. */
const tones: Partial<Record<NonNullable<CalloutProps['variant']>, string>> = {
    success: 'callout-success',
    warning: 'callout-warn',
    danger: 'callout-danger',
};

/**
 * Flux's Callout on the design system's status roles. Flux paints `success`, `warning` and `danger` with Tailwind's
 * green, yellow and red (its warning measured 2.84:1); this adds the matching class from portal.css, so a page only
 * says which status it means. `secondary` and the default stay as Flux draws them from the themed zinc ramp.
 */
export function Callout({ variant, className, ...props }: CalloutProps) {
    return <FluxCallout variant={variant} className={cx(variant && tones[variant], className)} {...props} />;
}

Callout.Heading = FluxCallout.Heading;
Callout.Text = FluxCallout.Text;
Callout.Link = FluxCallout.Link;

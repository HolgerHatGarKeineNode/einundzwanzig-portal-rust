import { Badge, type BadgeProps } from '@fluxui-dev/react';

import { cx } from '@/lib/cx';

export type StatusTone = 'success' | 'warn' | 'danger' | 'neutral' | 'accent';

type Props = Omit<BadgeProps, 'color' | 'variant'> & { tone: StatusTone };

/**
 * A Flux badge on the design system's roles instead of a Tailwind hue: success, warn and danger for states, neutral
 * for a plain tag, accent for the one emphasis a list may carry. A category (new meetup, new date) is a neutral badge
 * with its domain's plate swatch as the icon, because colour belongs to the plates (DESIGN.md §1).
 */
export function StatusBadge({ tone, className, ...props }: Props) {
    return <Badge className={cx(`badge-${tone}`, className)} {...props} />;
}

import { Accordion as BaseAccordion } from '@base-ui/react/accordion';
import { ChevronDownIcon } from '@fluxui-dev/react/icons';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';

/**
 * Stand-in for `<flux:accordion>` / `<flux:accordion.item heading="…">`. Like Flux, items open independently
 * unless `exclusive` is set. The panel animates its height in 250ms and not at all under reduced motion.
 */
function AccordionRoot({
    exclusive = false,
    className,
    children,
}: {
    exclusive?: boolean;
    className?: string;
    children: ReactNode;
}) {
    return (
        <BaseAccordion.Root multiple={!exclusive} className={cx('flex flex-col', className)}>
            {children}
        </BaseAccordion.Root>
    );
}

/** `level` sets the header's element: Base UI's default is h3, wrong right under a page's h1. */
function AccordionItem({
    heading,
    level = 3,
    disabled,
    children,
}: {
    heading: ReactNode;
    level?: 2 | 3;
    disabled?: boolean;
    children: ReactNode;
}) {
    return (
        <BaseAccordion.Item disabled={disabled} className="border-b border-line last:border-b-0">
            <BaseAccordion.Header className="m-0" render={level === 2 ? <h2 /> : undefined}>
                <BaseAccordion.Trigger className="group flex min-h-11 w-full items-center justify-between gap-4 py-2 text-start text-sm font-medium text-ink data-disabled:opacity-50">
                    {heading}
                    <ChevronDownIcon
                        variant="mini"
                        className="shrink-0 text-ink-muted transition-transform duration-(--duration-quick) group-data-panel-open:rotate-180 motion-reduce:transition-none"
                    />
                </BaseAccordion.Trigger>
            </BaseAccordion.Header>
            <BaseAccordion.Panel className="h-(--accordion-panel-height) overflow-hidden transition-[height] duration-(--duration-base) ease-(--ease-out-quart) data-ending-style:h-0 data-starting-style:h-0 motion-reduce:transition-none">
                <div className="pb-4">{children}</div>
            </BaseAccordion.Panel>
        </BaseAccordion.Item>
    );
}

export const Accordion = Object.assign(AccordionRoot, { Item: AccordionItem });

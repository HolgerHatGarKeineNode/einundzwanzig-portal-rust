import { Popover as BasePopover } from '@base-ui/react/popover';
import { Children, isValidElement, type ReactElement, type ReactNode } from 'react';

import { cx } from '@/lib/cx';

import { popupClasses } from './styles';

type PanelProps = { className?: string; children: ReactNode; 'aria-label'?: string };

/** The floating content. Written where Blade writes `<flux:popover>`. */
function PopoverPanel(_props: PanelProps): ReactNode {
    return null;
}

/**
 * Stand-in for `<flux:dropdown>` holding a trigger and a `<flux:popover>`: the first child is the trigger (any
 * button, usually Flux's), `<Popover.Panel>` is the content. Escape and an outside click close it, and focus goes
 * back to the trigger.
 */
function PopoverRoot({ align = 'start', children }: { align?: 'start' | 'center' | 'end'; children: ReactNode }) {
    const parts = Children.toArray(children).filter(isValidElement);
    const panel = parts.find((child) => child.type === PopoverPanel) as ReactElement<PanelProps> | undefined;
    const trigger = parts.find((child) => child.type !== PopoverPanel) as ReactElement | undefined;

    return (
        <BasePopover.Root>
            <BasePopover.Trigger render={trigger} />
            <BasePopover.Portal>
                <BasePopover.Positioner sideOffset={6} align={align} collisionPadding={16} className="z-50">
                    <BasePopover.Popup
                        aria-label={panel?.props['aria-label']}
                        className={cx(popupClasses, 'max-h-none p-4 text-ink', panel?.props.className)}
                    >
                        {panel?.props.children}
                    </BasePopover.Popup>
                </BasePopover.Positioner>
            </BasePopover.Portal>
        </BasePopover.Root>
    );
}

export const Popover = Object.assign(PopoverRoot, { Panel: PopoverPanel });

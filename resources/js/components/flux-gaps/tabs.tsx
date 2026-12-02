import { Tabs as BaseTabs } from '@base-ui/react/tabs';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';

type GroupProps = {
    value?: string;
    defaultValue?: string;
    onValueChange?: (value: string) => void;
    className?: string;
    children: ReactNode;
};

/**
 * Stand-ins for `<flux:tab.group>`, `<flux:tabs>`, `<flux:tab name>` and `<flux:tab.panel name>`: same names,
 * same `name` prop. Arrow keys move between tabs, Home/End jump, Enter or Space activates (manual activation,
 * so a panel that loads data does not fire on every arrow press).
 */
function TabGroup({ value, defaultValue, onValueChange, className, children }: GroupProps) {
    return (
        <BaseTabs.Root
            value={value}
            defaultValue={defaultValue}
            onValueChange={(next) => onValueChange?.(String(next))}
            className={cx('flex flex-col gap-4', className)}
        >
            {children}
        </BaseTabs.Root>
    );
}

export function Tabs({
    className,
    children,
    ...props
}: {
    className?: string;
    children: ReactNode;
    'aria-label'?: string;
}) {
    return (
        <BaseTabs.List
            {...props}
            className={cx('flex gap-4 overflow-x-auto border-b border-line [scrollbar-width:none]', className)}
        >
            {children}
        </BaseTabs.List>
    );
}

function TabItem({ name, className, children }: { name: string; className?: string; children: ReactNode }) {
    return (
        <BaseTabs.Tab
            value={name}
            className={cx(
                // The selected tab is marked three ways: ink colour, weight and a 2px accent-content underline
                // (6.01:1 light), so state never rests on colour alone (1.4.1).
                '-mb-px flex h-11 shrink-0 items-center border-b-2 border-transparent px-1 text-sm font-medium whitespace-nowrap text-ink-muted',
                'hover:text-ink data-active:border-accent-content data-active:font-semibold data-active:text-ink',
                'focus-visible:-outline-offset-2',
                className,
            )}
        >
            {children}
        </BaseTabs.Tab>
    );
}

function TabPanel({ name, className, children }: { name: string; className?: string; children: ReactNode }) {
    return (
        <BaseTabs.Panel value={name} className={cx('focus-visible:outline-offset-4', className)}>
            {children}
        </BaseTabs.Panel>
    );
}

export const Tab = Object.assign(TabItem, { Group: TabGroup, Panel: TabPanel });

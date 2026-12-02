import { Input } from '@fluxui-dev/react';
import { MagnifyingGlassIcon } from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

type Props = {
    value: string;
    placeholder: string;
    label: string;
    /** Other query values to keep, such as the service type filter. */
    query?: Record<string, string | string[]>;
    className?: string;
};

/**
 * The old `wire:model.live="search"`: typing filters after a short pause, keeps the page state and scroll, and
 * replaces the history entry so Back leaves the list instead of stepping through every keystroke.
 */
export function SearchField({ value, placeholder, label, query = {}, className }: Props) {
    const [term, setTerm] = useState(value);
    const first = useRef(true);
    const keep = useRef(query);
    keep.current = query;

    useEffect(() => {
        if (first.current) {
            first.current = false;
            return;
        }
        const timer = window.setTimeout(() => {
            router.get(
                window.location.pathname,
                { ...keep.current, ...(term ? { search: term } : {}) },
                { preserveState: true, preserveScroll: true, replace: true },
            );
        }, 300);
        return () => window.clearTimeout(timer);
    }, [term]);

    return (
        <Input
            type="search"
            icon={MagnifyingGlassIcon}
            placeholder={placeholder}
            aria-label={label}
            value={term}
            onValueChange={(next) => setTerm(String(next))}
            clearable
            className={className}
        />
    );
}

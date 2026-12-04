import { useTranslator } from '@/lib/translation';

/**
 * A list band's description: the paginator total, then one line on what the list is. The total follows the search
 * (`für „…“`), so it replaces the toolbar's result count instead of repeating it, and is announced when it changes.
 */
export function BandLead({
    total,
    label,
    search,
    children,
}: {
    total: number;
    /** The counted noun, `tChoice('city|cities', total)`. */
    label: string;
    search?: string;
    children: string;
}) {
    const { t } = useTranslator();
    return (
        <>
            <span aria-live="polite">
                <span className="font-semibold text-ink tabular-nums">{total}</span> {label}
                {search ? ` ${t('for “:search”', { search })}` : ''}
            </span>
            {' · '}
            {children}
        </>
    );
}

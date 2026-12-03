/**
 * A list band's description: the paginator total, then one line on what the list is. The total follows the search
 * (`für „…“`), so it replaces the toolbar's result count instead of repeating it, and is announced when it changes.
 */
export function BandLead({
    total,
    one,
    many,
    search,
    children,
}: {
    total: number;
    one: string;
    many: string;
    search?: string;
    children: string;
}) {
    return (
        <>
            <span aria-live="polite">
                <span className="font-semibold text-ink tabular-nums">{total}</span> {total === 1 ? one : many}
                {search ? ` für „${search}“` : ''}
            </span>
            {' · '}
            {children}
        </>
    );
}

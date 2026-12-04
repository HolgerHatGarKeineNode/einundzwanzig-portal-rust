import { ChevronLeftIcon, ChevronRightIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';

import { cx } from '@/lib/cx';
import { interpolate, useTranslator } from '@/lib/translation';
import type { Paginated } from '@/types/pages/shared';

const control =
    'flex min-h-10 min-w-10 items-center justify-center rounded-md px-2 font-mono text-sm font-semibold transition-colors duration-(--duration-quick)';

/**
 * Laravel's paginator links with the old `pagination.*` lines ("Zeige 1 bis 15 von 326 Ergebnissen"). Flux React's own
 * pagination prints English and draws page numbers in zinc-400 (2.9:1); here every control is ink on the surface and
 * 40px square.
 */
export function Pagination<T>({ paginator }: { paginator: Paginated<T> }) {
    const { t } = useTranslator();
    if (paginator.total === 0) return null;

    const pages = paginator.links.slice(1, -1);

    return (
        <nav
            aria-label={t('Pagination Navigation')}
            className="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-4"
        >
            <p className="text-sm text-ink-muted">
                {interpolate(t('pagination.showing'), {
                    first: <span className="font-mono font-semibold text-ink">{paginator.from}</span>,
                    last: <span className="font-mono font-semibold text-ink">{paginator.to}</span>,
                    total: <span className="font-mono font-semibold text-ink">{paginator.total}</span>,
                })}
            </p>
            {paginator.last_page > 1 ? (
                <ul className="flex flex-wrap items-center gap-1">
                    <li>
                        <PageLink url={paginator.prev_page_url} label={withoutArrow(t('pagination.previous'))}>
                            <ChevronLeftIcon variant="micro" />
                        </PageLink>
                    </li>
                    {pages.map((page, index) =>
                        page.url === null ? (
                            <li key={`gap-${index}`} aria-hidden className={cx(control, 'text-ink-muted')}>
                                {page.label}
                            </li>
                        ) : (
                            <li key={page.label}>
                                {page.active ? (
                                    <span aria-current="page" className={cx(control, 'bg-ink text-surface-raised')}>
                                        {page.label}
                                    </span>
                                ) : (
                                    <PageLink url={page.url} label={t('Go to page :page', { page: page.label })}>
                                        {page.label}
                                    </PageLink>
                                )}
                            </li>
                        ),
                    )}
                    <li>
                        <PageLink url={paginator.next_page_url} label={withoutArrow(t('pagination.next'))}>
                            <ChevronRightIcon variant="micro" />
                        </PageLink>
                    </li>
                </ul>
            ) : null}
        </nav>
    );
}

/** The lines carry `&laquo;`/`&raquo;` for the old arrow links; here the arrow is the icon. */
function withoutArrow(line: string) {
    return line.replace(/\s*&[lr]aquo;\s*/g, '');
}

function PageLink({ url, label, children }: { url: string | null; label: string; children: React.ReactNode }) {
    if (url === null) {
        return (
            <span aria-disabled="true" className={cx(control, 'text-ink-muted opacity-60')}>
                {children}
                <span className="sr-only">{label}</span>
            </span>
        );
    }
    return (
        <Link
            href={url}
            preserveScroll={false}
            aria-label={label}
            className={cx(control, 'text-ink hover:bg-surface-sunken')}
        >
            {children}
        </Link>
    );
}

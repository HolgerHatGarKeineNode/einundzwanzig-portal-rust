import { type ReactNode, useEffect } from 'react';

/**
 * The layout around every page: keeps `<html lang>` on the page's locale. The root view sets it for the first response
 * only, and Inertia fires no `navigate` for a visit that ends on the URL it started from (`/change_lang_country`
 * redirects back, which Inertia turns into a history replace), so the page props are the one thing every update passes.
 */
export function DocumentLanguage({ locale, children }: { locale?: unknown; children: ReactNode }) {
    useEffect(() => {
        if (typeof locale === 'string') document.documentElement.lang = locale.replace('_', '-');
    }, [locale]);

    return children;
}

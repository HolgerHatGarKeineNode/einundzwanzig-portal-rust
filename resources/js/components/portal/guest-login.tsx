import { Link } from '@inertiajs/react';

import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';

/**
 * The old action cell offered "Log in" to guests only; a signed-in viewer without rights sees an empty cell. Parity
 * keeps it in every row (courses/meetups `index.blade.php`), so it is quiet: muted, a hairline underline, and the
 * accent only on hover, where it no longer repeats down the column as the loudest thing in the table.
 */
export function GuestLogin() {
    const { t } = useTranslator();
    const { auth, loginUrl } = useShared();
    if (auth.user) return null;

    return (
        <Link
            href={loginUrl}
            className="inline-flex min-h-11 items-center rounded-sm text-sm text-ink-muted underline decoration-line-strong underline-offset-4 hover:text-ink hover:decoration-accent-content"
        >
            {t('Log in')}
        </Link>
    );
}

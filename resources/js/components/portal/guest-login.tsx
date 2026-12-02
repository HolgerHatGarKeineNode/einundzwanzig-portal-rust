import { Link } from '@inertiajs/react';

import { useShared } from '@/lib/shared';

/** The old action cell offered "Log in" to guests only; a signed-in viewer without rights sees an empty cell. */
export function GuestLogin() {
    const { auth, loginUrl } = useShared();
    if (auth.user) return null;

    return (
        <Link
            href={loginUrl}
            className="inline-flex min-h-10 items-center rounded-sm text-sm font-medium text-accent-content underline underline-offset-4"
        >
            Anmelden
        </Link>
    );
}

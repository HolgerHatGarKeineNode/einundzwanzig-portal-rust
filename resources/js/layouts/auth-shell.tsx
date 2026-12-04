import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppMark } from '@/components/app-mark';
import { useTranslator } from '@/lib/translation';

/**
 * The frame of the sign-in pages, after the old `components/layouts/auth/simple.blade.php`: one centred column.
 * The form sits on a raised card on the plain page surface.
 */
export function AuthShell({ children }: { children: ReactNode }) {
    const { t } = useTranslator();
    return (
        <div className="flex min-h-dvh flex-col items-center justify-center gap-6 bg-surface p-4 sm:p-8">
            <main className="flex w-full max-w-sm flex-col gap-6 rounded-card bg-surface-raised p-6 text-ink shadow-raised sm:p-8">
                <Link href="/welcome" className="flex items-center gap-3 self-start rounded-md">
                    <AppMark />
                    <span className="font-display text-lg font-bold">{t('EINUNDZWANZIG Portal')}</span>
                </Link>
                {children}
            </main>
        </div>
    );
}

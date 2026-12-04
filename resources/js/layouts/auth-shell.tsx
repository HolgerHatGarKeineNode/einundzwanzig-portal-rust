import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppMark } from '@/components/app-mark';
import { Plate } from '@/components/plate';
import { useTranslator } from '@/lib/translation';

/**
 * The frame of the sign-in pages, after the old `components/layouts/auth/simple.blade.php`: one centred column.
 * The auth plate fills the page; the form sits on a solid card, so no texture runs under a label or an input.
 */
export function AuthShell({ children }: { children: ReactNode }) {
    const { t } = useTranslator();
    return (
        <Plate domain="auth" className="flex min-h-dvh flex-col items-center justify-center gap-6 p-4 sm:p-8">
            <main className="flex w-full max-w-sm flex-col gap-6 rounded-plate bg-surface-raised p-6 text-ink shadow-plate sm:p-8">
                <Link href="/welcome" className="flex items-center gap-3 self-start rounded-md">
                    <AppMark />
                    <span className="font-display text-lg font-bold">{t('EINUNDZWANZIG Portal')}</span>
                </Link>
                {children}
            </main>
        </Plate>
    );
}

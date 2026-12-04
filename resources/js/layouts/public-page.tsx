import type { ReactNode } from 'react';

import { SeoHead } from '@/components/portal/seo-head';
import { AppShell } from '@/layouts/app-shell';
import { cx } from '@/lib/cx';
import { useShared } from '@/lib/shared';
import { ownPhoto } from '@/lib/avatar';
import type { SeoProps } from '@/types/pages/shared';

type Props = {
    seo: SeoProps;
    children: ReactNode;
    /** `list` caps at 1280px; `wide` lets a map run the full width of Main. */
    width?: 'list' | 'wide';
};

/** Every public page inside the app frame: the SEO head, the shell, one content column. */
export function PublicPage({ seo, children, width = 'list' }: Props) {
    const { country, auth } = useShared();
    const user = auth.user
        ? {
              name: auth.user.name,
              avatar: ownPhoto(auth.user.profile_photo_url) ?? null,
              npub: auth.user.npub,
              shortNpub: auth.user.short_npub,
          }
        : null;

    return (
        <>
            <SeoHead seo={seo} />
            <AppShell country={country} user={user}>
                <div className={cx('mx-auto flex w-full min-w-0 flex-col gap-8', width === 'list' && 'max-w-7xl')}>
                    {children}
                </div>
            </AppShell>
        </>
    );
}

import { Navlist } from '@fluxui-dev/react';
import { BoltIcon, KeyIcon, LinkIcon, SwatchIcon, UserIcon } from '@fluxui-dev/react/icons';
import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { PlateHeader } from '@/components/plate';
import { PublicPage } from '@/layouts/public-page';
import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';
import type { SettingsNav } from '@/types/pages/settings';
import type { SeoProps } from '@/types/pages/shared';

type Props = {
    seo: SeoProps;
    nav: SettingsNav;
    heading: string;
    subheading?: string;
    /**
     * An item the page sends you to, shown like the current one. Not `aria-current`: that would claim the visitor is
     * on that page. The passwordless password page points at "Konten verbinden" this way.
     */
    pointTo?: string;
    children: ReactNode;
};

/**
 * The path without its country: the items link under the chosen language's country, which need not be the country
 * of the page's URL.
 */
const pageOf = (url: string) => new URL(url, 'http://x').pathname.split('/').slice(2).join('/');

/**
 * The old `components/settings/layout.blade.php`: "Einstellungen", the settings navigation beside the page, and
 * the page's own heading. The password page has no item, as in the old navigation, where it was commented out.
 */
export function SettingsPage({ seo, nav, heading, subheading, pointTo, children }: Props) {
    const { t } = useTranslator();
    const current = pageOf(usePage().url);
    const items = [
        { href: nav.profile, icon: UserIcon, label: t('Profile') },
        { href: nav.appearance, icon: SwatchIcon, label: t('Appearance') },
        { href: nav.apiTokens, icon: KeyIcon, label: t('API Tokens') },
        { href: nav.webhooks, icon: BoltIcon, label: t('Webhooks') },
        { href: nav.linkIdentity, icon: LinkIcon, label: t('Konten verbinden') },
    ];

    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="settings"
                title={t('Settings')}
                description={t('Manage your profile and account settings')}
            />
            <div className="flex flex-col gap-8 md:flex-row">
                <Navlist aria-label={t('Settings')} className="w-full shrink-0 md:w-56">
                    {items.map((item) => (
                        <Navlist.Item
                            key={item.label}
                            href={item.href}
                            icon={item.icon}
                            current={pageOf(item.href) === current}
                            className={cx(
                                'data-current:bg-surface-raised data-current:text-ink hover:data-current:text-ink dark:data-current:bg-surface-raised',
                                pointTo === item.href && 'bg-surface-raised text-ink ring-1 ring-line-strong',
                            )}
                        >
                            {item.label}
                        </Navlist.Item>
                    ))}
                </Navlist>
                <section className="flex min-w-0 max-w-lg flex-1 flex-col gap-6" aria-labelledby="settings-heading">
                    <header className="flex flex-col gap-1">
                        <h2 id="settings-heading" className="font-display text-xl font-semibold text-ink">
                            {heading}
                        </h2>
                        {subheading ? <p className="text-sm text-ink-muted">{subheading}</p> : null}
                    </header>
                    {children}
                </section>
            </div>
        </PublicPage>
    );
}

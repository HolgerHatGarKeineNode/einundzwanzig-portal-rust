import { AppearanceSwitch } from '@/components/appearance-switch';
import { SettingsPage } from '@/layouts/settings-page';
import { useTranslator } from '@/lib/translation';
import type { SettingsAppearanceProps } from '@/types/pages/settings';

/** `settings.appearance`: light, dark or system, kept by Flux in the browser as before. */
export default function Appearance({ seo, nav }: SettingsAppearanceProps) {
    const { t } = useTranslator();
    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading={t('Appearance')}
            subheading={t('Update the appearance settings for your account')}
        >
            <AppearanceSwitch />
        </SettingsPage>
    );
}

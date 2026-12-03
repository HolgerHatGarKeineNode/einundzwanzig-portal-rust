import { AppearanceSwitch } from '@/components/appearance-switch';
import { SettingsPage } from '@/layouts/settings-page';
import type { SettingsAppearanceProps } from '@/types/pages/settings';

/** `settings.appearance`: light, dark or system, kept by Flux in the browser as before. */
export default function Appearance({ seo, nav }: SettingsAppearanceProps) {
    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading="Darstellung"
            subheading="Aktualisieren Sie die Darstellungseinstellungen für Ihr Konto"
        >
            <AppearanceSwitch />
        </SettingsPage>
    );
}

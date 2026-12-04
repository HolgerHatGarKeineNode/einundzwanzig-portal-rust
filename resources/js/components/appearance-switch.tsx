import { type Appearance, Radio, useAppearance } from '@fluxui-dev/react';

import { useTranslator } from '@/lib/translation';

/** Light, dark or system, saved by Flux like `$flux.appearance` in the old portal. */
export function AppearanceSwitch() {
    const { t } = useTranslator();
    const { appearance, setAppearance } = useAppearance();

    return (
        <Radio.Group<Appearance>
            variant="segmented"
            size="sm"
            aria-label={t('Appearance')}
            value={appearance}
            onValueChange={(value) => setAppearance(value)}
        >
            <Radio value="light">{t('Light')}</Radio>
            <Radio value="dark">{t('Dark')}</Radio>
            <Radio value="system">{t('System')}</Radio>
        </Radio.Group>
    );
}

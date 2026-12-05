import { Select } from '@fluxui-dev/react';
import { router } from '@inertiajs/react';

import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { LanguageOption } from '@/types/pages/shared';

/** The old `livewire:language.selector`: picking a language visits its switch URL. */
export function LanguageSelect({ languages, label }: { languages: LanguageOption[]; label?: string }) {
    const { t } = useTranslator();
    const { langCountry } = useShared();

    return (
        <Select
            label={label ?? t('Sprache wählen')}
            value={langCountry}
            onValueChange={(value) => {
                const url = languages.find((language) => language.value === value)?.url;
                if (url) router.visit(url);
            }}
        >
            {languages.map((language) => (
                <Select.Option key={language.value} value={language.value}>
                    {language.label}
                </Select.Option>
            ))}
        </Select>
    );
}

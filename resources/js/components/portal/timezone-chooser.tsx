import { router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { useTranslator } from '@/lib/translation';

type TimezoneChooserProps = {
    /** `DateTimeZone::listIdentifiers()`. */
    timezones: string[];
    /** The zone this request shows times in. */
    value: string;
    /** `PUT { timezone }`, which saves it for the signed-in user and returns to the page. */
    url: string;
    label: string;
    description?: string;
};

/** The old `livewire:timezone.chooser`: a searchable list of every timezone; picking one saves it. */
export function TimezoneChooser({ timezones, value, url, label, description }: TimezoneChooserProps) {
    const { t } = useTranslator();

    return (
        <Combobox
            label={label}
            description={description}
            placeholder={t('Wähle deine Zeitzone...')}
            value={value}
            onValueChange={(zone) => {
                if (zone) router.put(url, { timezone: zone }, { preserveScroll: true });
            }}
        >
            {timezones.map((zone) => (
                <Combobox.Option key={zone} value={zone}>
                    {zone}
                </Combobox.Option>
            ))}
        </Combobox>
    );
}

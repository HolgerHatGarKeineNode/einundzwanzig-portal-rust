import { Button } from '@fluxui-dev/react';
import { CalendarDateRangeIcon, ClipboardDocumentIcon } from '@fluxui-dev/react/icons';
import { useState } from 'react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { Popover } from '@/components/flux-gaps/popover';
import { copyToClipboard } from '@/lib/clipboard';
import { useTranslator } from '@/lib/translation';
import type { CalendarStream } from '@/types/pages/shared';

type Props = {
    calendar: CalendarStream;
    /**
     * Numbered per page from 1, as the old request counter did: the meetup landing page renders the picker twice,
     * and `calendar-stream-1-*` / `calendar-stream-2-*` keep every selector unambiguous.
     */
    instance: number;
};

/**
 * The old `<x-calendar-stream-picker>`. It changes nothing the visitor chose elsewhere: it reads the defaults once,
 * lets the three lists differ for this one link, and copies the feed URL with or without the country.
 */
export function CalendarStreamPicker({ calendar, instance }: Props) {
    const { t } = useTranslator();
    const id = `calendar-stream-${instance}`;
    const [country, setCountry] = useState(calendar.defaults.country);
    const [language, setLanguage] = useState(calendar.defaults.language);
    const [timezone, setTimezone] = useState(calendar.defaults.timezone);

    const buildUrl = (scoped: boolean) => {
        const url = new URL(calendar.baseUrl, window.location.origin);
        url.searchParams.set('language', language);
        url.searchParams.set('timezone', timezone);
        if (scoped) url.searchParams.set('country', country);
        else url.searchParams.delete('country');
        return url.toString();
    };

    return (
        <Popover align="start">
            <Button icon={CalendarDateRangeIcon} className="min-h-11" data-testid={`${id}-trigger`}>
                {t('Kalender abonnieren')}
            </Button>
            <Popover.Panel aria-label={t('Kalender abonnieren')} className="w-80 max-w-[calc(100vw-2rem)]">
                <div data-testid={`${id}-panel`} className="flex flex-col gap-4">
                    <div data-testid={`${id}-country`}>
                        <Combobox
                            label={t('Land')}
                            placeholder={t('Suche dein Land...')}
                            value={country}
                            onValueChange={(value) => value && setCountry(value)}
                        >
                            {calendar.countries.map((option) => (
                                <Combobox.Option key={option.code} value={option.code}>
                                    {`${option.name} (${option.code.toUpperCase()})`}
                                </Combobox.Option>
                            ))}
                        </Combobox>
                    </div>
                    <div data-testid={`${id}-language`}>
                        <Combobox
                            label={t('Sprache')}
                            placeholder={t('Suche deine Sprache...')}
                            value={language}
                            onValueChange={(value) => value && setLanguage(value)}
                        >
                            {calendar.languages.map((option) => (
                                <Combobox.Option key={option.code} value={option.code}>
                                    {option.name}
                                </Combobox.Option>
                            ))}
                        </Combobox>
                    </div>
                    <div data-testid={`${id}-timezone`}>
                        <Combobox
                            label={t('Zeitzone')}
                            placeholder={t('Suche Zeitzone...')}
                            value={timezone}
                            onValueChange={(value) => value && setTimezone(value)}
                        >
                            {calendar.timezones.map((zone) => (
                                <Combobox.Option key={zone} value={zone}>
                                    {zone}
                                </Combobox.Option>
                            ))}
                        </Combobox>
                    </div>
                    <div className="flex flex-col gap-2 pt-1">
                        <Button
                            align="start"
                            icon={ClipboardDocumentIcon}
                            className="h-auto! min-h-11 w-full py-2 whitespace-normal!"
                            onClick={() => copyToClipboard(buildUrl(false), t)}
                            data-testid={`${id}-copy-all`}
                        >
                            {t('Kalenderlink kopieren (alle Länder)')}
                        </Button>
                        <Button
                            align="start"
                            icon={ClipboardDocumentIcon}
                            className="h-auto! min-h-11 w-full py-2 whitespace-normal!"
                            onClick={() => copyToClipboard(buildUrl(true), t)}
                            data-testid={`${id}-copy-scoped`}
                        >
                            {t('Kalenderlink kopieren (nur :country)', { country: country.toUpperCase() })}
                        </Button>
                    </div>
                </div>
            </Popover.Panel>
        </Popover>
    );
}

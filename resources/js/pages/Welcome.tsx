import { Button, Heading, Select, Text } from '@fluxui-dev/react';
import { ArrowRightStartOnRectangleIcon, MapIcon, UserGroupIcon } from '@fluxui-dev/react/icons';
import { Link, router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { RegionChooser } from '@/components/portal/region-chooser';
import { SeoHead } from '@/components/portal/seo-head';
import { Wordmark } from '@/components/wordmark';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { WelcomeProps } from '@/types/pages/misc';

/**
 * `/welcome`, the front door, after einundzwanzig.space: one centred column of about 640 px on the page surface,
 * no panel and no photo. The old portal's wordmark, "Bitcoin Meetups" as the h1 (as in the old portal), the claim and
 * the community line under it, then the actions: meetups is the one primary action, the map follows, the login is
 * the quiet third. Language, country and region close the column below a hairline. The old night panel repeated the
 * two actions as cards; those duplicates are gone.
 */
export default function Welcome({
    seo,
    meetupsUrl,
    mapUrl,
    dashboardUrl,
    languages,
    countries,
    countryUrls,
    regionChooser,
}: WelcomeProps) {
    const { t } = useTranslator();
    const { country, langCountry } = useShared();

    return (
        <>
            <SeoHead seo={seo} />
            <div className="flex min-h-dvh bg-surface text-ink">
                <main className="mx-auto flex w-full max-w-160 flex-col justify-center gap-10 px-6 py-12 sm:px-8 sm:py-16">
                    <Link href="/" className="self-start rounded-md">
                        <Wordmark className="size-24 sm:size-28" />
                        <span className="sr-only">{t('EINUNDZWANZIG')}</span>
                    </Link>

                    <div className="flex flex-col gap-4">
                        <Heading
                            level={1}
                            size="xl"
                            className="font-display text-4xl leading-display font-bold tracking-display sm:text-5xl"
                        >
                            {t('Bitcoin Meetups')}
                        </Heading>
                        <p className="text-xl leading-snug font-semibold text-pretty text-ink sm:text-2xl">
                            {t('Verbinde dich mit Bitcoinern in deiner Nähe')}
                        </p>
                        <Text size="lg" className="text-ink-muted">
                            {t('Finde deine lokale Community')}
                        </Text>
                    </div>

                    <nav aria-label={t('Getting started')} className="flex flex-col gap-3 sm:flex-row sm:flex-wrap">
                        <Button href={meetupsUrl} variant="primary" icon={UserGroupIcon}>
                            {t('Alle Meetups anzeigen')}
                        </Button>
                        <Button href={mapUrl} icon={MapIcon}>
                            {t('Kartenansicht öffnen')}
                        </Button>
                        <Button href={dashboardUrl} variant="ghost" icon={ArrowRightStartOnRectangleIcon}>
                            {t('Login')}
                        </Button>
                    </nav>

                    <div className="grid gap-4 border-t border-line pt-8 sm:grid-cols-2">
                        <Select
                            label={t('Sprache wählen')}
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
                        <Combobox
                            label={t('Country')}
                            placeholder={t('Wähle dein Land...')}
                            value={country}
                            onValueChange={(code) => {
                                if (code && countryUrls[code]) router.visit(countryUrls[code]);
                            }}
                        >
                            {countries.map((option) => (
                                <Combobox.Option key={option.code} value={option.code}>
                                    {option.name}
                                </Combobox.Option>
                            ))}
                        </Combobox>
                        <RegionChooser chooser={regionChooser} className="sm:col-span-2" />
                    </div>
                </main>
            </div>
        </>
    );
}

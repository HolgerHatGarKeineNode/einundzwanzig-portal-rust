import { Button, Heading, Select, Text } from '@fluxui-dev/react';
import { ArrowRightStartOnRectangleIcon, MapIcon, UserGroupIcon } from '@fluxui-dev/react/icons';
import { Link, router } from '@inertiajs/react';

import { AppMark } from '@/components/app-mark';
import { Combobox } from '@/components/flux-gaps/combobox';
import { Plate } from '@/components/plate';
import { RegionChooser } from '@/components/portal/region-chooser';
import { SeoHead } from '@/components/portal/seo-head';
import { useShared } from '@/lib/shared';
import type { WelcomeProps } from '@/types/pages/misc';

/**
 * `/welcome`, the front door. The old split layout stays: what to do on the left, the promise on the right. The
 * Unsplash photo gives way to the hero plate, which below lg becomes the band the page opens with, so the plate is
 * never dropped on a phone. Meetups is the one primary action; the map follows, the login is the quiet third.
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
    const { country, langCountry } = useShared();

    return (
        <>
            <SeoHead seo={seo} />
            <div className="flex min-h-dvh flex-col bg-surface text-ink lg:flex-row">
                <main className="flex flex-1 items-center justify-center px-4 py-12 sm:px-8">
                    <div className="flex w-full max-w-80 flex-col gap-8">
                        <Link href="/" className="self-center rounded-xl">
                            <AppMark className="size-24 rounded-xl text-5xl" />
                            <span className="sr-only">EINUNDZWANZIG</span>
                        </Link>

                        <Heading
                            level={1}
                            size="xl"
                            className="text-center font-display text-4xl font-bold tracking-tight"
                        >
                            Bitcoin Meetups
                        </Heading>

                        <nav aria-label="Einstieg" className="flex flex-col gap-3">
                            <Button href={meetupsUrl} variant="primary" icon={UserGroupIcon} className="w-full">
                                Alle Meetups anzeigen
                            </Button>
                            <Button href={mapUrl} variant="filled" icon={MapIcon} className="w-full">
                                Kartenansicht öffnen
                            </Button>
                            <Button
                                href={dashboardUrl}
                                variant="ghost"
                                icon={ArrowRightStartOnRectangleIcon}
                                className="w-full"
                            >
                                Login
                            </Button>
                        </nav>

                        <div className="flex flex-col gap-4 border-t border-line pt-6">
                            <Select
                                label="Sprache wählen"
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
                                label="Land"
                                placeholder="Wähle dein Land..."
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
                            <RegionChooser chooser={regionChooser} />
                        </div>
                    </div>
                </main>

                <Plate
                    domain="hero"
                    role="region"
                    aria-label="Verbinde dich mit Bitcoinern in deiner Nähe"
                    className="order-first flex min-h-56 items-end p-3 sm:p-4 lg:order-none lg:m-4 lg:min-h-0 lg:flex-1 lg:rounded-plate lg:p-8"
                >
                    <div className="plate-scrim flex max-w-xl flex-col gap-4 p-6 lg:p-10">
                        <p className="font-display text-3xl font-bold tracking-tight text-ink xl:text-4xl">
                            Verbinde dich mit Bitcoinern in deiner Nähe
                        </p>
                        <div>
                            <Text size="lg" className="font-semibold text-ink">
                                Bitcoin Meetups
                            </Text>
                            <Text className="text-ink-muted">Finde deine lokale Community</Text>
                        </div>
                    </div>
                </Plate>
            </div>
        </>
    );
}

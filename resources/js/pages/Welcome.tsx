import { Button, Heading, Select } from '@fluxui-dev/react';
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
 * Unsplash photo gives way to the hero gradient (kyoto-dusk), which below lg becomes the band the page opens with.
 * The claim sits in white on the gradient's first stop, held as calm sky above the dusk (`.hero-dusk`, portal.css);
 * from lg two solid link cards sit on the dusk at the bottom (the meetup list and the map, each with its domain
 * plate), so the plate is not three quarters empty gradient. The props carry no meetup counts (`countries` is the
 * whole chooser list), so the cards make no numeric claim. Below lg the band is only claim plus a short dusk,
 * so the actions follow early. Meetups is the one primary action; the map follows, the login is the quiet third.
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
                <main className="flex flex-1 justify-center px-4 py-10 sm:px-8 lg:py-12">
                    <div className="flex w-full max-w-80 flex-col gap-8 lg:justify-between">
                        <div className="flex flex-col gap-8 lg:my-auto">
                            <Link href="/" className="self-center rounded-xl">
                                <AppMark className="size-16 rounded-xl text-3xl! lg:size-24 lg:rounded-2xl lg:text-5xl!" />
                                <span className="sr-only">EINUNDZWANZIG</span>
                            </Link>

                            <Heading
                                level={1}
                                size="xl"
                                className="text-center font-display text-4xl font-bold tracking-display"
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
                        </div>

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

                <section
                    aria-label="Verbinde dich mit Bitcoinern in deiner Nähe"
                    className="hero-dusk order-first flex flex-col justify-between gap-12 px-6 pt-8 pb-12 sm:px-10 sm:pt-10 lg:order-none lg:m-4 lg:flex-1 lg:rounded-plate lg:p-16"
                >
                    <div className="flex max-w-2xl flex-col gap-4 sm:gap-6">
                        <p className="font-display text-3xl font-bold tracking-display text-white sm:text-4xl xl:text-5xl">
                            Verbinde dich mit Bitcoinern in deiner Nähe
                        </p>
                        <div className="flex flex-col gap-1">
                            <p className="text-xl font-semibold text-white">Bitcoin Meetups</p>
                            <p className="text-lg text-zinc-300">Finde deine lokale Community</p>
                        </div>
                    </div>

                    <div className="hidden max-w-2xl gap-4 lg:grid xl:grid-cols-2">
                        <Link
                            href={meetupsUrl}
                            className="group flex items-center gap-4 rounded-plate bg-surface-raised p-6 text-ink shadow-plate"
                        >
                            <Plate domain="meetups" live className="size-14 shrink-0 rounded-xl" />
                            <span className="flex min-w-0 flex-col gap-1">
                                <span className="font-semibold">Alle Meetups</span>
                                <span className="text-sm text-ink-muted underline-offset-4 group-hover:underline">
                                    Termine, Kontakte und Kalender
                                </span>
                            </span>
                        </Link>
                        <Link
                            href={mapUrl}
                            className="group flex items-center gap-4 rounded-plate bg-surface-raised p-6 text-ink shadow-plate"
                        >
                            <Plate domain="map" live className="size-14 shrink-0 rounded-xl" />
                            <span className="flex min-w-0 flex-col gap-1">
                                <span className="font-semibold">Meetups auf der Karte</span>
                                <span className="text-sm text-ink-muted underline-offset-4 group-hover:underline">
                                    Finde das nächste in deiner Nähe
                                </span>
                            </span>
                        </Link>
                    </div>
                </section>
            </div>
        </>
    );
}

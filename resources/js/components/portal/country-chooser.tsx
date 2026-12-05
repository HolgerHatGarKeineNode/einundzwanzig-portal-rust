import { GlobeEuropeAfricaIcon } from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { useTranslator } from '@/lib/translation';
import type { CountryOption } from '@/types/pages/shared';

type CountryChooserProps = {
    countries: CountryOption[];
    /** The selected code; a code outside the list shows the placeholder, as the old `offeredCountry` gave way. */
    value: string;
    /** Where picking a country goes. */
    urlOf: (code: string) => string | undefined;
    label?: string;
    /** Names the chooser where it has no visible label, such as in the mobile header. */
    'aria-label'?: string;
    /**
     * A button of flag and code instead of a field, for the mobile header: the accessible name reads the label and the
     * country, the code hides below 360px, where the flag alone has to carry it.
     */
    compact?: boolean;
    className?: string;
};

/** The old `country.chooser`: a searchable list of every country with its flag; picking one visits its URL. */
export function CountryChooser({
    countries,
    value,
    urlOf,
    label,
    'aria-label': ariaLabel,
    compact = false,
    className,
}: CountryChooserProps) {
    const { t } = useTranslator();
    const selected = countries.find((country) => country.code === value);
    const name = compact && selected ? `${ariaLabel}: ${selected.name}` : ariaLabel;

    return (
        <Combobox
            label={label}
            aria-label={name}
            trigger={compact ? <CompactTrigger country={selected} /> : undefined}
            placeholder={t('Wähle dein Land...')}
            value={value}
            onValueChange={(code) => {
                const url = code ? urlOf(code) : undefined;
                if (url) router.visit(url);
            }}
            className={className}
        >
            {countries.map((country) => (
                <Combobox.Option key={country.code} value={country.code}>
                    <span className="flex min-w-0 items-center gap-2">
                        <img src={country.flag} alt="" loading="lazy" className="h-3 w-4 shrink-0 rounded-xs" />
                        {country.name}
                    </span>
                </Combobox.Option>
            ))}
        </Combobox>
    );
}

/**
 * The flag at 20×15 (the flags are 4:3) and the code in caps; with no country offered, a globe stands in. The hairline
 * ring keeps a black stripe, as in the German flag, from melting into the zinc-950 header in dark mode.
 */
function CompactTrigger({ country }: { country: CountryOption | undefined }) {
    if (!country) return <GlobeEuropeAfricaIcon aria-hidden className="size-5 shrink-0" />;
    return (
        <>
            <img
                src={country.flag}
                alt=""
                className="aspect-4/3 w-5 shrink-0 rounded-xs ring-1 ring-black/10 dark:ring-white/25"
            />
            <span aria-hidden className="hidden uppercase min-[360px]:inline">
                {country.code}
            </span>
        </>
    );
}

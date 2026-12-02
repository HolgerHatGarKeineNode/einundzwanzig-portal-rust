/**
 * Handler contract for `Welcome`, `KiAssistent` and `Kaninchenbau`, derived from the old `livewire/welcome.blade.php`,
 * `livewire/ki-assistent.blade.php` and `helper/follow-the-rabbit.blade.php`. Conventions in `./shared.ts`.
 */

import type { CountryOption, LanguageOption, PageProps, RegionChooser } from './shared';

export type WelcomeProps = PageProps<{
    /** `country_or_region_route('meetups.index')` and `('meetups.map')`: follow the chosen country and region. */
    meetupsUrl: string;
    mapUrl: string;
    /** `/{country}/dashboard`, the country of the chosen language (`de` for `de-DE`). */
    dashboardUrl: string;
    languages: LanguageOption[];
    countries: CountryOption[];
    /** Where choosing a country goes, by code; leaving a region on the way, as `country.chooser` did. */
    countryUrls: Record<string, string>;
    regionChooser: RegionChooser | null;
}>;

export type KiAssistentProps = PageProps<{
    /** `url('/mcp')`, the connector address the visitor copies. */
    mcpUrl: string;
    languages: LanguageOption[];
    apiReferenceUrl: string;
    portalUrl: string;
}>;

export type KaninchenbauProps = PageProps<Record<never, never>>;

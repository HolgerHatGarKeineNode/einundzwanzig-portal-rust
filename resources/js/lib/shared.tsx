import { usePage } from '@inertiajs/react';
import { createContext, type ReactNode, useContext } from 'react';

import type { SharedProps } from '@/types/pages/shared';

const NO_TRANSLATIONS = { locale: 'de', fallbackLocale: 'en', lines: {}, choices: {} };

const Override = createContext<Partial<SharedProps> | null>(null);

/**
 * Lets the dev preview stand in for the shared props a real response carries (`?page=` in Dev/Showcase renders a
 * page with fixture props, but the request itself carries the dev page's shared props).
 */
export function SharedPropsOverride({ value, children }: { value: Partial<SharedProps>; children: ReactNode }) {
    return <Override.Provider value={value}>{children}</Override.Provider>;
}

/** The shared props with the defaults a public page needs while the middleware does not send them all yet. */
export function useShared(): SharedProps {
    const props = usePage<Partial<SharedProps>>().props;
    const override = useContext(Override);
    const merged = { ...props, ...override };

    return {
        appName: merged.appName ?? 'EINUNDZWANZIG Portal',
        status: merged.status ?? null,
        auth: merged.auth ?? { user: null },
        country: merged.country ?? 'de',
        locale: merged.locale ?? 'de',
        langCountry: merged.langCountry ?? 'de-DE',
        languageOptions: merged.languageOptions ?? [],
        countryOptions: merged.countryOptions ?? [],
        countrySwitchUrl: merged.countrySwitchUrl ?? '',
        userTimezone: merged.userTimezone ?? null,
        timezoneOptions: merged.timezoneOptions ?? [],
        loginUrl: merged.loginUrl ?? '/login',
        meetupPrivacyHint: merged.meetupPrivacyHint ?? null,
        ledMeetups: merged.ledMeetups ?? [],
        translations: merged.translations ?? NO_TRANSLATIONS,
    };
}

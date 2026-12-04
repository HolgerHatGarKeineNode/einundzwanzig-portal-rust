import type { LanguageOption, PageProps } from '@/types/pages/shared';

/**
 * `auth.login` (`livewire/auth/login.blade.php`): Nostr (NIP-07) first, the retiring Lightning login behind an
 * accordion. The session holds the challenge and `k1`; the page only shows them.
 */
export type LoginProps = PageProps<{
    /** The NIP-07 challenge the kind-22242 event must carry; valid for five minutes. */
    nostrChallenge: string;
    /** Uppercase bech32 LNURL of the callback for `k1`. */
    lnurl: string;
    /** The LNURL as an SVG QR code, a `data:` URL. */
    qrCode: string;
    /** Polled every four seconds; answers `{ url }` once a wallet signed `k1`. */
    lightningStatusUrl: string;
    /** `POST { k1, elapsed_seconds }`, polled every four seconds; answers `{ error }`. */
    checkErrorUrl: string;
    /** `POST { signed_event }`; redirects on success, flashes `errors.email` on failure. */
    nostrLoginUrl: string;
    k1: string;
    languages: LanguageOption[];
}>;

/** `auth.mobile`: the mobile app's browser sign-in. */
export type MobileLoginProps = {
    /** The signed-in user, who may connect the app in one click; null for a guest. */
    userName: string | null;
    /** The device the app named, at most 64 characters. */
    deviceName: string;
    /** Null for a signed-in user. */
    lnurl: string | null;
    qrCode: string | null;
    /** Polled every four seconds; answers `{ url }` once a wallet signed the page's `k1`. */
    statusUrl: string;
    /** `POST`, signed-in only: hands the app a token. */
    confirmUrl: string;
    /** `POST`: signs out and shows the page again for the same app request. */
    switchAccountUrl: string;
};

/** `auth.mobile.nostr`: fires Amber (NIP-55) with the `k1` it must sign. */
export type MobileNostrLaunchProps = {
    k1: string;
    /** `einundzwanzig://signed/<k1>/`, where Amber appends the signed event. */
    callbackUrl: string;
};

/** The page that hands a fresh token to the app. */
export type AppHandoffProps = {
    /** `einundzwanzig://auth?token=…`. */
    deepLink: string;
};

/** Passport's consent page for an MCP client (`mcp/authorize.blade.php`). */
export type OAuthAuthorizeProps = {
    client: { id: string; name: string };
    userEmail: string;
    scopes: { id: string; description: string }[];
    /** Must come back with the answer; the session holds the request it belongs to. */
    authToken: string;
    csrfToken: string;
    /** `POST` approves, `DELETE` (a hidden field of the native form) denies. */
    action: string;
};

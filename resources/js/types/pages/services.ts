/**
 * Handler contract for `Services/Index` and `Services/Landingpage`, derived from the old
 * `livewire/services/{index,landingpage}.blade.php` and `App\Enums\SelfHostedServiceType`. Conventions in
 * `./shared.ts`.
 */

import type { LocalMoment, PageProps, Paginated } from './shared';

/** The enum's values; label and colour live in `@/lib/service-types`, as `label()` and `color()` did. */
export type ServiceType =
    | 'alby'
    | 'btcpay_server'
    | 'electrum_fulcrum_server'
    | 'lnbits_server'
    | 'mempool'
    | 'nostr_blossom_server'
    | 'nostr_client'
    | 'nostr_relay_server'
    | 'pkarr_dns_server'
    | 'other';

export type ServiceAccess = {
    url_clearnet: string | null;
    url_onion: string | null;
    url_i2p: string | null;
    url_pkdns: string | null;
    ip: string | null;
};

/** Null when the entry is anonymous or the user is gone: shows "Anonymous". */
export type ServiceCreator = {
    name: string;
    profile_photo_url: string | null;
    /** npub, for the njump link. */
    nostr: string | null;
} | null;

export type ServiceRow = ServiceAccess & {
    id: number;
    name: string;
    url: string;
    type: ServiceType | null;
    created_by: ServiceCreator;
    created_at: LocalMoment;
    /** Null when it equals `created_at`, so the second line stays hidden as before. */
    updated_at: LocalMoment | null;
};

export type ServicesIndexProps = PageProps<{
    services: Paginated<ServiceRow>;
    search: string;
    /**
     * `?type=` as the server applied it; null means all. One type at a time, as the old `typeFilter` toggled: picking
     * the selected chip again clears it.
     */
    selectedType: ServiceType | null;
    createUrl: string | null;
}>;

export type ServicesLandingpageProps = PageProps<{
    service: ServiceAccess & {
        id: number;
        name: string;
        type: ServiceType | null;
        /** Plain text, shown with its line breaks. */
        intro: string | null;
        /** Plain text contact line. */
        contact: string | null;
        created_by: ServiceCreator;
        created_at: LocalMoment;
        updated_at: LocalMoment | null;
    };
    editUrl: string | null;
    /** DELETE target; null when the viewer may not delete. */
    deleteUrl: string | null;
    indexUrl: string;
}>;

/** The form's fields, named as the old `ServiceForm`'s public properties. */
export type ServiceFormValues = ServiceAccess & {
    name: string;
    type: ServiceType | null;
    intro: string | null;
    contact: string | null;
    anonymous: boolean;
};

export type ServicesFormProps = PageProps<{
    /** Null on the create page. */
    service: { id: number; name: string } | null;
    form: ServiceFormValues;
    /** `submit` takes a POST on the create page and a PUT on the edit page. */
    urls: { submit: string; cancel: string };
}>;

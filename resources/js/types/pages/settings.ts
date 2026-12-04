import type { LanguageOption, LocalMoment, PageProps } from '@/types/pages/shared';

/** The settings navigation; every item under the chosen language's country. */
export type SettingsNav = {
    profile: string;
    appearance: string;
    apiTokens: string;
    webhooks: string;
    linkIdentity: string;
};

type SettingsPage<T> = PageProps<T & { nav: SettingsNav }>;

/** `settings.profile`, with the timezone chooser, the language selector and account deletion. */
export type SettingsProfileProps = SettingsPage<{
    name: string;
    timezone: string;
    /** `DateTimeZone::listIdentifiers()`. */
    timezones: string[];
    languages: LanguageOption[];
    /** `PUT { name }`; `DELETE { password }` deletes the account. */
    updateUrl: string;
    /** `PUT { timezone }`. */
    timezoneUrl: string;
}>;

export type SettingsAppearanceProps = SettingsPage<Record<never, never>>;

export type SettingsPasswordProps = SettingsPage<{
    /** `PUT { current_password, password, password_confirmation }`. */
    updateUrl: string;
    /** False for a Nostr- or Lightning-only account, which has no password to change. */
    hasPassword: boolean;
}>;

export type ApiToken = {
    id: number;
    name: string;
    last_used_at: LocalMoment | null;
    created_at: LocalMoment | null;
    /** `DELETE`. */
    destroy_url: string;
};

export type SettingsApiTokensProps = SettingsPage<{
    tokens: ApiToken[];
    /** `POST { name }`; the plain text comes back once as the flash value `plainTextToken`. */
    storeUrl: string;
    now: LocalMoment;
}>;

export type WebhookStatus = 'pending' | 'rejected' | 'disabled' | 'active' | 'paused';

export type WebhookSubscriptionRow = {
    id: number;
    url: string;
    resources: string[];
    revealSecret: boolean;
    status: WebhookStatus;
    active: boolean;
    /** Only while `revealSecret` is on. */
    secret: string | null;
    /** `PUT { url, resources, reveal_secret }`; `DELETE` removes the subscription. */
    updateUrl: string;
    /** `PUT`: pauses an active subscription or resumes a paused one. */
    activityUrl: string;
};

/** `settings.webhooks`; a new subscription's secret comes back once as the flash value `plainTextSecret`. */
export type SettingsWebhooksProps = SettingsPage<{
    subscriptions: WebhookSubscriptionRow[];
    allowedResources: string[];
    /** `POST { url, resources, reveal_secret }`. */
    storeUrl: string;
    /** `einundzwanzig.webhooks.contact_npub`; null hides the contact block. */
    contactNpub: string | null;
}>;

/** The live Nostr profile (kind 0). Always `null` until relay fetching is ported. */
export type NostrProfile = {
    name: string | null;
    about: string | null;
    picture: string | null;
    nip05: string | null;
    lud16: string | null;
    website: string | null;
};

/** What an account brings into the merge. */
export type MergeAccount = {
    id: number;
    name: string;
    photo: string;
    hasPhoto: boolean;
    createdAt: LocalMoment | null;
    reputation: number;
    hasLightning: boolean;
    hasNostr: boolean;
    roles: string[];
    leaderMeetups: string[];
    memberMeetups: string[];
    /** Created records per category, only those with any. */
    counts: { label: string; count: number }[];
};

export type ProfileSource = 'survivor' | 'loser' | 'nostr';

export type ProfileOption = {
    source: ProfileSource;
    preview: string;
    /** The current account has no photo, so this would be its first. */
    isNew: boolean;
};

/** The confirm step, once a signature proved an npub. */
export type IdentityProof = {
    npub: string;
    willMerge: boolean;
    survivor: MergeAccount;
    loser: MergeAccount | null;
    nostrProfile: NostrProfile | null;
    photoOptions: ProfileOption[];
    nameOptions: ProfileOption[];
    choices: { photo: ProfileSource; name: ProfileSource };
};

/** `settings.link-identity`: prove a Nostr key, then link it or merge its account into this one. */
export type SettingsLinkIdentityProps = SettingsPage<{
    mode: 'linked' | 'lightning_hint' | 'prove_nostr';
    /** The challenge to sign while `mode` is `prove_nostr`. */
    challenge: string | null;
    /** The content the signed kind-22242 event must carry. */
    intent: string;
    proof: IdentityProof | null;
    /** `POST { event }`; `DELETE` drops the proof. */
    proofUrl: string;
    /** `POST { photo, name, acknowledgedBackup }`. */
    confirmUrl: string;
    dashboardUrl: string;
}>;

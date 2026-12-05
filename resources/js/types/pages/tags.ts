import type { PageProps } from './shared';

/** A suggestion awaiting review. */
export type ModerationPendingRow = {
    id: number;
    name: string;
    type: string | null;
    icon: string;
    /** A promise to visitors (issue #149), marked read-only. */
    commitment: boolean;
    /** Every stored name, for the editor to start from. */
    names: Record<string, string>;
    /** Only the locales that carry one. */
    descriptions: Record<string, string>;
    creator: string | null;
    createdAt: string | null;
};

/** An approved tag, with every locale's name and description for the editor. */
export type ModerationVocabularyRow = {
    id: number;
    name: string;
    type: string | null;
    icon: string;
    featured: boolean;
    orderColumn: number | null;
    names: Record<string, string>;
    /** Only the locales that carry one. */
    descriptions: Record<string, string>;
    copiedNames: boolean;
    commitment: boolean;
    /** Taggings across every taggable type. */
    usage: number;
    /** Taggings whose model was created in the last twelve months. */
    recentUsage: number;
    eventSharePercent: number;
    /** On more than 80 % of all meetup events, from five events on. */
    tooBroad: boolean;
    /** Used, but at most once in the last twelve months. */
    tooRare: boolean;
};

/** A button of the description's language switch. */
export type ModerationLanguage = {
    code: string;
    name: string;
    /** The first country the language maps to; null without one. */
    flag: string | null;
};

export type TagsModerationProps = PageProps<{
    tab: 'pending' | 'vocabulary';
    pending: ModerationPendingRow[];
    vocabulary: ModerationVocabularyRow[];
    /** The locale whose description the editor writes at first; the switch changes it. */
    editLocale: string;
    locales: string[];
    languages: ModerationLanguage[];
    /** All meetup events, the base of the "zu breit" share. */
    totalEvents: number;
    icons: string[];
    reorderStatus: string | null;
    baseUrl: string;
}>;

import type { PageProps } from './shared';

/** A suggestion awaiting review. */
export type ModerationPendingRow = {
    id: number;
    name: string;
    type: string | null;
    icon: string;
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
};

export type TagsModerationProps = PageProps<{
    tab: 'pending' | 'vocabulary';
    pending: ModerationPendingRow[];
    vocabulary: ModerationVocabularyRow[];
    /** The locale whose description the editor writes. */
    editLocale: string;
    locales: string[];
    icons: string[];
    reorderStatus: string | null;
    baseUrl: string;
}>;

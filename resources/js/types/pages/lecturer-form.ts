import type { LocalMoment, PageProps } from './shared';

/** The form's fields, named as the PHP components' public properties. */
export type LecturerFormValues = {
    name: string;
    subtitle: string | null;
    intro: string | null;
    description: string | null;
    active: boolean;
    website: string | null;
    twitter_username: string | null;
    nostr: string | null;
    lightning_address: string | null;
    lnurl: string | null;
    node_id: string | null;
    paynym: string | null;
};

/** What the edit page shows of the lecturer besides its fields. */
export type FormLecturer = {
    id: number;
    name: string;
    /** The original upload, not a conversion. */
    avatar: string | null;
    creatorName: string | null;
    createdAt: LocalMoment | null;
    updatedAt: LocalMoment | null;
};

export type LecturerFormProps = PageProps<{
    /** `null` on the create page. */
    lecturer: FormLecturer | null;
    form: LecturerFormValues;
    urls: { submit: string };
}>;

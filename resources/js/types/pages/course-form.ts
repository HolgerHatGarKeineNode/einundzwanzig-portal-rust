import type { LocalMoment, PageProps } from './shared';

/** The form's fields, named as the PHP components' public properties. */
export type CourseFormValues = {
    name: string;
    lecturer_id: string | null;
    description: string | null;
};

/** What the edit page shows of the course besides its fields. */
export type FormCourse = {
    id: number;
    name: string;
    /** The original upload, not a conversion. */
    logo: string | null;
    creatorName: string | null;
    createdAt: LocalMoment | null;
    updatedAt: LocalMoment | null;
};

export type CourseFormProps = PageProps<{
    /** `null` on the create page. */
    course: FormCourse | null;
    form: CourseFormValues;
    lecturers: { id: number; name: string }[];
    urls: { submit: string };
}>;

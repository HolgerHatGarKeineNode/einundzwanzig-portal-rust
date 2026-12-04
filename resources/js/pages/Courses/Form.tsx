import { Button, Field, Input, Text, Textarea } from '@fluxui-dev/react';
import { useForm } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, formGrid, FormPanel, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { CourseFormProps, CourseFormValues } from '@/types/pages/course-form';
import { requiredMark } from '@/components/portal/required-mark';

type SavedValues = CourseFormValues & { logo: File | null };

/** `courses.create` and `courses.edit`: the course's logo, name, lecturer and description. */
export default function CourseForm({ seo, course, form: initial, lecturers, urls }: CourseFormProps) {
    const { t } = useTranslator();
    const { status } = useShared();
    const form = useForm<SavedValues>({ ...initial, logo: null });
    const { data, setData, errors, processing } = form;

    // Inertia sends a form with a file as multipart under any method, so the edit is a real PUT.
    const save = () => (course ? form.put(urls.submit, { preserveScroll: true }) : form.post(urls.submit));

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <PlateHeader
                    form
                    description={t('Name, Logo und Beschreibung des Kurses.')}
                    domain="courses"
                    title={course ? `${t('Kurs bearbeiten')}: ${course.name}` : t('Neuen Kurs erstellen')}
                />

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        save();
                    }}
                >
                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Grundlegende Informationen')}</Legend>
                        <div className={formGrid}>
                            <div className="flex flex-col gap-3">
                                {course?.logo ? (
                                    <img
                                        src={course.logo}
                                        alt="Logo"
                                        className="size-20 rounded border border-line object-cover"
                                    />
                                ) : null}
                                <FileUpload
                                    label={t('Logo')}
                                    accept="image/jpeg,image/png,image/webp,image/avif"
                                    text={t('JPEG, PNG, WebP or AVIF, at most 5 MB and 4000 × 4000 pixels')}
                                    onChange={(files) => setData('logo', files[0] ?? null)}
                                />
                                {errors.logo ? <Field.Error message={errors.logo} /> : null}
                            </div>
                            {course ? (
                                <Input
                                    label={t('ID')}
                                    descriptionTrailing={t('System-generierte ID (nur lesbar)')}
                                    value={String(course.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label={t('Name')}
                                badge={requiredMark}
                                required
                                descriptionTrailing={t('Der Anzeigename für diesen Kurs')}
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            <div className="flex flex-col gap-2">
                                <Combobox
                                    label={`${t('Dozent')} *`}
                                    description={t('Der Dozent, der diesen Kurs leitet')}
                                    placeholder={t('Dozent auswählen')}
                                    empty={t('No matching lecturer found.')}
                                    value={data.lecturer_id}
                                    onValueChange={(id) => setData('lecturer_id', id)}
                                >
                                    {lecturers.map((lecturer) => (
                                        <Combobox.Option key={lecturer.id} value={String(lecturer.id)}>
                                            {lecturer.name}
                                        </Combobox.Option>
                                    ))}
                                </Combobox>
                                {errors.lecturer_id ? <Field.Error message={errors.lecturer_id} /> : null}
                            </div>
                        </div>
                        <Textarea
                            label={t('Beschreibung')}
                            descriptionTrailing={t('Ausführliche Beschreibung des Kurses')}
                            rows={6}
                            value={data.description ?? ''}
                            onChange={(change) => setData('description', change.target.value)}
                            error={errors.description}
                        />
                    </Fieldset>

                    {course ? (
                        <FormPanel title={t('Systeminformationen')}>
                            <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                                <Input
                                    label={t('Erstellt von')}
                                    descriptionTrailing={t('Ersteller des Kurses')}
                                    value={course.creatorName ?? t('Unbekannt')}
                                    disabled
                                />
                                <Input
                                    label={t('Erstellt am')}
                                    descriptionTrailing={t('Wann dieser Kurs erstellt wurde')}
                                    value={course.createdAt ? asDateTime(course.createdAt) : ''}
                                    disabled
                                />
                                <Input
                                    label={t('Aktualisiert am')}
                                    descriptionTrailing={t('Letzte Änderungszeit')}
                                    value={course.updatedAt ? asDateTime(course.updatedAt) : ''}
                                    disabled
                                />
                            </div>
                        </FormPanel>
                    ) : null}

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button variant="ghost" type="button" onClick={() => history.back()}>
                            {t('Abbrechen')}
                        </Button>
                        <div className="flex flex-wrap items-center gap-4">
                            {course && status ? <Text className="font-medium text-success">{status}</Text> : null}
                            {processing ? <Text className="text-sm">{t('Wird gespeichert…')}</Text> : null}
                            <Button variant="primary" type="submit">
                                {course ? t('Kurs aktualisieren') : t('Kurs erstellen')}
                            </Button>
                        </div>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

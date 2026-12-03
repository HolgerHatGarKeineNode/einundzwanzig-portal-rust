import { Button, Field, Heading, Input, Text, Textarea } from '@fluxui-dev/react';
import { useForm } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { Fieldset, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import type { CourseFormProps, CourseFormValues } from '@/types/pages/course-form';

type SavedValues = CourseFormValues & { logo: File | null };

/** `courses.create` and `courses.edit`: the course's logo, name, lecturer and description. */
export default function CourseForm({ seo, course, form: initial, lecturers, urls }: CourseFormProps) {
    const { status } = useShared();
    const form = useForm<SavedValues>({ ...initial, logo: null });
    const { data, setData, errors, processing } = form;

    // Inertia sends a form with a file as multipart under any method, so the edit is a real PUT.
    const save = () => (course ? form.put(urls.submit, { preserveScroll: true }) : form.post(urls.submit));

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <Heading level={1} size="xl">
                    {course ? `Kurs bearbeiten: ${course.name}` : 'Neuen Kurs erstellen'}
                </Heading>

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        save();
                    }}
                >
                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Grundlegende Informationen</Legend>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            <div className="flex flex-col gap-3">
                                {course?.logo ? (
                                    <img
                                        src={course.logo}
                                        alt="Logo"
                                        className="size-20 rounded border border-line object-cover"
                                    />
                                ) : null}
                                <FileUpload
                                    label="Logo"
                                    accept="image/jpeg,image/png,image/webp,image/avif"
                                    text="JPEG, PNG, WebP oder AVIF, höchstens 5 MB und 4000 × 4000 Pixel"
                                    onChange={(files) => setData('logo', files[0] ?? null)}
                                />
                                {errors.logo ? <Field.Error message={errors.logo} /> : null}
                            </div>
                            {course ? (
                                <Input
                                    label="ID"
                                    descriptionTrailing="System-generierte ID (nur lesbar)"
                                    value={String(course.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label="Name"
                                badge="*"
                                required
                                descriptionTrailing="Der Anzeigename für diesen Kurs"
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            <div className="flex flex-col gap-2">
                                <Combobox
                                    label="Dozent *"
                                    description="Der Dozent, der diesen Kurs leitet"
                                    placeholder="Dozent auswählen"
                                    empty="Kein passender Dozent gefunden."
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
                            label="Beschreibung"
                            descriptionTrailing="Ausführliche Beschreibung des Kurses"
                            rows={6}
                            value={data.description ?? ''}
                            onChange={(change) => setData('description', change.target.value)}
                            error={errors.description}
                        />
                    </Fieldset>

                    {course ? (
                        <Fieldset className="flex flex-col gap-6">
                            <Legend>Systeminformationen</Legend>
                            <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                                <Input
                                    label="Erstellt von"
                                    descriptionTrailing="Ersteller des Kurses"
                                    value={course.creatorName ?? 'Unbekannt'}
                                    disabled
                                />
                                <Input
                                    label="Erstellt am"
                                    descriptionTrailing="Wann dieser Kurs erstellt wurde"
                                    value={course.createdAt ? asDateTime(course.createdAt) : ''}
                                    disabled
                                />
                                <Input
                                    label="Aktualisiert am"
                                    descriptionTrailing="Letzte Änderungszeit"
                                    value={course.updatedAt ? asDateTime(course.updatedAt) : ''}
                                    disabled
                                />
                            </div>
                        </Fieldset>
                    ) : null}

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button variant="ghost" type="button" onClick={() => history.back()}>
                            Abbrechen
                        </Button>
                        <div className="flex flex-wrap items-center gap-4">
                            {course && status ? (
                                <Text className="font-medium text-success-content">{status}</Text>
                            ) : null}
                            {processing ? <Text className="text-sm">Wird gespeichert…</Text> : null}
                            <Button variant="primary" type="submit">
                                {course ? 'Kurs aktualisieren' : 'Kurs erstellen'}
                            </Button>
                        </div>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

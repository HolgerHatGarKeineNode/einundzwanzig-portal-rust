import { Button, Field, Heading, Input, Switch, Text, Textarea } from '@fluxui-dev/react';
import { useForm } from '@inertiajs/react';

import { Fieldset, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import type { LecturerFormProps, LecturerFormValues } from '@/types/pages/lecturer-form';

type SavedValues = LecturerFormValues & { avatar: File | null };
type TextField = Exclude<keyof LecturerFormValues, 'active'>;

/** `lecturers.create` and `lecturers.edit`: the lecturer's avatar, details, links and payment details. */
export default function LecturerForm({ seo, lecturer, form: initial, urls }: LecturerFormProps) {
    const { status } = useShared();
    const form = useForm<SavedValues>({ ...initial, avatar: null });
    const { data, setData, errors, processing } = form;

    // Inertia sends a form with a file as multipart under any method, so the edit is a real PUT.
    const save = () => (lecturer ? form.put(urls.submit, { preserveScroll: true }) : form.post(urls.submit));
    const text = (key: TextField, label: string, description: string, placeholder?: string, type?: string) => (
        <Input
            label={label}
            descriptionTrailing={description}
            placeholder={placeholder}
            type={type}
            value={data[key] ?? ''}
            onChange={(change) => setData(key, change.target.value)}
            error={errors[key]}
        />
    );

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <Heading level={1} size="xl">
                    {lecturer ? `Dozent bearbeiten: ${lecturer.name}` : 'Neuen Dozenten erstellen'}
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
                                {lecturer?.avatar ? (
                                    <img
                                        src={lecturer.avatar}
                                        alt="Avatar"
                                        className="size-20 rounded-full border border-line object-cover"
                                    />
                                ) : null}
                                <FileUpload
                                    label="Avatar"
                                    accept="image/jpeg,image/png,image/webp,image/avif"
                                    text="JPEG, PNG, WebP oder AVIF, höchstens 5 MB und 4000 × 4000 Pixel"
                                    onChange={(files) => setData('avatar', files[0] ?? null)}
                                />
                                {errors.avatar ? <Field.Error message={errors.avatar} /> : null}
                            </div>
                            {lecturer ? (
                                <Input
                                    label="ID"
                                    descriptionTrailing="System-generierte ID (nur lesbar)"
                                    value={String(lecturer.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label="Name"
                                badge="*"
                                required
                                descriptionTrailing="Vollständiger Name des Dozenten"
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            {text('subtitle', 'Untertitel', 'Kurze Berufsbezeichnung oder Rolle')}
                            <Switch
                                label="Status"
                                description="Ist dieser Dozent aktiv?"
                                checked={data.active}
                                onCheckedChange={(checked) => setData('active', checked)}
                            />
                        </div>
                        <Textarea
                            label="Einführung"
                            descriptionTrailing="Kurze Vorstellung (wird auf Kurs-Seiten angezeigt)"
                            rows={3}
                            value={data.intro ?? ''}
                            onChange={(change) => setData('intro', change.target.value)}
                            error={errors.intro}
                        />
                        <Textarea
                            label="Beschreibung"
                            descriptionTrailing="Ausführliche Beschreibung und Biografie"
                            rows={6}
                            value={data.description ?? ''}
                            onChange={(change) => setData('description', change.target.value)}
                            error={errors.description}
                        />
                    </Fieldset>

                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Links & Soziale Medien</Legend>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            {text(
                                'website',
                                'Webseite',
                                'Persönliche Webseite oder Portfolio',
                                'https://example.com',
                                'url',
                            )}
                            {text(
                                'twitter_username',
                                'Twitter Benutzername',
                                'Twitter-Handle ohne @ Symbol',
                                'benutzername',
                            )}
                            {text('nostr', 'Nostr', 'Nostr öffentlicher Schlüssel', 'npub...')}
                        </div>
                    </Fieldset>

                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Zahlungsinformationen</Legend>
                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            {text(
                                'lightning_address',
                                'Lightning Adresse',
                                'Lightning-Adresse für Zahlungen',
                                'name@getalby.com',
                            )}
                            {text('lnurl', 'LNURL', 'LNURL für Lightning-Zahlungen')}
                            {text('node_id', 'Node ID', 'Lightning Node ID')}
                            {text('paynym', 'PayNym', 'PayNym für Bitcoin-Zahlungen')}
                        </div>
                    </Fieldset>

                    {lecturer ? (
                        <Fieldset className="flex flex-col gap-6">
                            <Legend>Systeminformationen</Legend>
                            <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                                <Input
                                    label="Erstellt von"
                                    descriptionTrailing="Ersteller des Dozenten"
                                    value={lecturer.creatorName ?? 'Unbekannt'}
                                    disabled
                                />
                                <Input
                                    label="Erstellt am"
                                    descriptionTrailing="Wann dieser Dozent erstellt wurde"
                                    value={lecturer.createdAt ? asDateTime(lecturer.createdAt) : ''}
                                    disabled
                                />
                                <Input
                                    label="Aktualisiert am"
                                    descriptionTrailing="Letzte Änderungszeit"
                                    value={lecturer.updatedAt ? asDateTime(lecturer.updatedAt) : ''}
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
                            {lecturer && status ? (
                                <Text className="font-medium text-success-content">{status}</Text>
                            ) : null}
                            {processing ? <Text className="text-sm">Wird gespeichert…</Text> : null}
                            <Button variant="primary" type="submit">
                                {lecturer ? 'Dozent aktualisieren' : 'Dozenten erstellen'}
                            </Button>
                        </div>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

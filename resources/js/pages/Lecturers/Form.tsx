import { Button, Field, Input, Switch, Text, Textarea } from '@fluxui-dev/react';
import { useForm } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { Fieldset, formGrid, FormPanel, Legend } from '@/components/flux-gaps/fieldset';
import { FileUpload } from '@/components/flux-gaps/file-upload';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { LecturerFormProps, LecturerFormValues } from '@/types/pages/lecturer-form';
import { requiredMark } from '@/components/portal/required-mark';

type SavedValues = LecturerFormValues & { avatar: File | null };
type TextField = Exclude<keyof LecturerFormValues, 'active'>;

/** `lecturers.create` and `lecturers.edit`: the lecturer's avatar, details, links and payment details. */
export default function LecturerForm({ seo, lecturer, form: initial, urls }: LecturerFormProps) {
    const { t } = useTranslator();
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
                <PlateHeader
                    form
                    description={t('Profil, Links und Zahlungswege des Dozenten.')}
                    domain="lecturers"
                    title={lecturer ? `${t('Dozent bearbeiten')}: ${lecturer.name}` : t('Neuen Dozenten erstellen')}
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
                                {lecturer?.avatar ? (
                                    <img
                                        src={lecturer.avatar}
                                        alt="Avatar"
                                        className="size-20 rounded-full border border-line object-cover"
                                    />
                                ) : null}
                                <FileUpload
                                    label={t('Profilbild')}
                                    accept="image/jpeg,image/png,image/webp,image/avif"
                                    text={t('JPEG, PNG, WebP or AVIF, at most 5 MB and 4000 × 4000 pixels')}
                                    onChange={(files) => setData('avatar', files[0] ?? null)}
                                />
                                {errors.avatar ? <Field.Error message={errors.avatar} /> : null}
                            </div>
                            {lecturer ? (
                                <Input
                                    label={t('ID')}
                                    descriptionTrailing={t('System-generierte ID (nur lesbar)')}
                                    value={String(lecturer.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label={t('Name')}
                                badge={requiredMark}
                                required
                                descriptionTrailing={t('Vollständiger Name des Dozenten')}
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            {text('subtitle', t('Untertitel'), t('Kurze Berufsbezeichnung oder Rolle'))}
                            {/* A wrapper keeps the grid row from stretching the field, so the switch stays beside its label. */}
                            <div className="self-start">
                                <Switch
                                    align="start"
                                    label={t('Status')}
                                    description={t('Ist dieser Dozent aktiv?')}
                                    checked={data.active}
                                    onCheckedChange={(checked) => setData('active', checked)}
                                />
                            </div>
                        </div>
                        <Textarea
                            label={t('Einführung')}
                            descriptionTrailing={t('Kurze Vorstellung (wird auf Kurs-Seiten angezeigt)')}
                            rows={3}
                            value={data.intro ?? ''}
                            onChange={(change) => setData('intro', change.target.value)}
                            error={errors.intro}
                        />
                        <Textarea
                            label={t('Beschreibung')}
                            descriptionTrailing={t('Ausführliche Beschreibung und Biografie')}
                            rows={6}
                            value={data.description ?? ''}
                            onChange={(change) => setData('description', change.target.value)}
                            error={errors.description}
                        />
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Links & Soziale Medien')}</Legend>
                        <div className={formGrid}>
                            {text(
                                'website',
                                t('Webseite'),
                                t('Persönliche Webseite oder Portfolio'),
                                'https://example.com',
                                'url',
                            )}
                            {text(
                                'twitter_username',
                                t('Twitter Benutzername'),
                                t('Twitter-Handle ohne @ Symbol'),
                                'benutzername',
                            )}
                            {text('nostr', t('Nostr'), t('Nostr öffentlicher Schlüssel'), 'npub...')}
                        </div>
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Zahlungsinformationen')}</Legend>
                        <div className={formGrid}>
                            {text(
                                'lightning_address',
                                t('Lightning Adresse'),
                                t('Lightning-Adresse für Zahlungen'),
                                'name@getalby.com',
                            )}
                            {text('lnurl', t('LNURL'), t('LNURL für Lightning-Zahlungen'))}
                            {text('node_id', t('Node ID'), t('Lightning Node ID'))}
                            {text('paynym', t('PayNym'), t('PayNym für Bitcoin-Zahlungen'))}
                        </div>
                    </Fieldset>

                    {lecturer ? (
                        <FormPanel title={t('Systeminformationen')}>
                            <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                                <Input
                                    label={t('Erstellt von')}
                                    descriptionTrailing={t('Ersteller des Dozenten')}
                                    value={lecturer.creatorName ?? t('Unbekannt')}
                                    disabled
                                />
                                <Input
                                    label={t('Erstellt am')}
                                    descriptionTrailing={t('Wann dieser Dozent erstellt wurde')}
                                    value={lecturer.createdAt ? asDateTime(lecturer.createdAt) : ''}
                                    disabled
                                />
                                <Input
                                    label={t('Aktualisiert am')}
                                    descriptionTrailing={t('Letzte Änderungszeit')}
                                    value={lecturer.updatedAt ? asDateTime(lecturer.updatedAt) : ''}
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
                            {lecturer && status ? <Text className="font-medium text-success">{status}</Text> : null}
                            {processing ? <Text className="text-sm">{t('Wird gespeichert…')}</Text> : null}
                            <Button variant="primary" type="submit">
                                {lecturer ? t('Dozent aktualisieren') : t('Dozenten erstellen')}
                            </Button>
                        </div>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

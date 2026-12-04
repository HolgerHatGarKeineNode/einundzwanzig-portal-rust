import { Button, Input, Select, Switch, Text, Textarea } from '@fluxui-dev/react';
import { Link, useForm } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { Fieldset, formGrid, Legend } from '@/components/flux-gaps/fieldset';
import { PublicPage } from '@/layouts/public-page';
import { serviceTypes } from '@/lib/service-types';
import { useShared } from '@/lib/shared';
import { type Translate, useTranslator } from '@/lib/translation';
import type { ServiceFormValues, ServicesFormProps, ServiceType } from '@/types/pages/services';
import { requiredMark } from '@/components/portal/required-mark';

type TextField = 'url_clearnet' | 'url_onion' | 'url_i2p' | 'url_pkdns' | 'ip';

const addresses = (
    t: Translate,
): { field: TextField; label: string; placeholder: string; description: string; type?: string }[] => [
    {
        field: 'url_clearnet',
        label: t('URL (Clearnet)'),
        placeholder: 'https://...',
        description: t('Normale Web-URL'),
        type: 'url',
    },
    {
        field: 'url_onion',
        label: t('URL (Onion/Tor)'),
        placeholder: 'http://...onion',
        description: t('Tor Hidden Service URL'),
    },
    { field: 'url_i2p', label: t('URL (I2P)'), placeholder: '...', description: t('I2P Adresse') },
    { field: 'url_pkdns', label: t('URL (pkdns)'), placeholder: '...', description: t('Pkarr DNS Adresse') },
    { field: 'ip', label: t('IP Adresse'), placeholder: '192.168.1.1', description: t('IP Adresse') },
];

/** `services.create` and `services.edit`: one form, the old `ServiceForm`. */
export default function ServicesForm({ seo, service, form: initial, urls }: ServicesFormProps) {
    const { t } = useTranslator();
    const { status } = useShared();
    const form = useForm<ServiceFormValues>(initial);
    const { data, setData, errors, processing } = form;

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <PlateHeader
                    form
                    description={t('Was der Service ist und wie man ihn erreicht.')}
                    domain="services"
                    title={service ? `${t('Service bearbeiten')}: ${service.name}` : t('Service anlegen')}
                />

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        if (service) form.put(urls.submit, { preserveScroll: true });
                        else form.post(urls.submit);
                    }}
                >
                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('Grundlegende Informationen')}</Legend>

                        <div className={formGrid}>
                            {service ? (
                                <Input
                                    label={t('ID')}
                                    descriptionTrailing={t('System-generierte ID (nur lesbar)')}
                                    value={String(service.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label={t('Name')}
                                badge={requiredMark}
                                required
                                descriptionTrailing={t('Der Name des Services')}
                                placeholder={service ? undefined : t('Name')}
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            <Select
                                label={t('Typ')}
                                badge={requiredMark}
                                required
                                descriptionTrailing={t('Art des Services')}
                                value={data.type ?? ''}
                                onValueChange={(value) => setData('type', (value || null) as ServiceType | null)}
                                error={errors.type}
                            >
                                <option value="">{t('Bitte wählen')}</option>
                                {serviceTypes.map((type) => (
                                    <option key={type.value} value={type.value}>
                                        {type.label}
                                    </option>
                                ))}
                            </Select>
                            <Switch
                                align="start"
                                label={service ? t('Anonym') : t('Anonym einstellen')}
                                description={
                                    service
                                        ? t('Service ohne Autorenangabe')
                                        : t('Service ohne Autorenangabe einstellen')
                                }
                                checked={data.anonymous}
                                onCheckedChange={(checked) => setData('anonymous', checked)}
                            />
                        </div>

                        <Textarea
                            label={t('Beschreibung')}
                            descriptionTrailing={t('Kurze Beschreibung des Services')}
                            rows={4}
                            value={data.intro ?? ''}
                            onChange={(change) => setData('intro', change.target.value)}
                            error={errors.intro}
                        />
                    </Fieldset>

                    <Fieldset panel disabled={processing} className="flex flex-col gap-6">
                        <Legend level={2}>{t('URLs & Erreichbarkeit')}</Legend>

                        <div className={formGrid}>
                            {addresses(t).map(({ field, label, placeholder, description, type }) => (
                                <Input
                                    key={field}
                                    type={type}
                                    label={label}
                                    placeholder={placeholder}
                                    descriptionTrailing={description}
                                    value={data[field] ?? ''}
                                    onChange={(change) => setData(field, change.target.value)}
                                    error={errors[field]}
                                />
                            ))}
                        </div>

                        <Textarea
                            label={t('Kontaktinformation')}
                            descriptionTrailing={t('Beliebige Kontaktinformationen (Signal, SimpleX, Email, etc.)')}
                            rows={3}
                            placeholder={t('Signal: @username, SimpleX: https://..., Email: ...')}
                            value={data.contact ?? ''}
                            onChange={(change) => setData('contact', change.target.value)}
                            error={errors.contact}
                        />
                    </Fieldset>

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button variant="ghost" render={<Link href={urls.cancel} />}>
                            {t('Abbrechen')}
                        </Button>
                        <div className="flex items-center gap-4">
                            {status ? <Text className="font-medium">{status}</Text> : null}
                            <Button variant="primary" type="submit">
                                {service ? t('Service aktualisieren') : t('Service erstellen')}
                            </Button>
                        </div>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

import { Button, Heading, Input, Select, Switch, Text, Textarea } from '@fluxui-dev/react';
import { Link, useForm } from '@inertiajs/react';

import { Fieldset, Legend } from '@/components/flux-gaps/fieldset';
import { PublicPage } from '@/layouts/public-page';
import { serviceTypes } from '@/lib/service-types';
import { useShared } from '@/lib/shared';
import type { ServiceFormValues, ServicesFormProps, ServiceType } from '@/types/pages/services';

type TextField = 'url_clearnet' | 'url_onion' | 'url_i2p' | 'url_pkdns' | 'ip';

const addresses: { field: TextField; label: string; placeholder: string; description: string; type?: string }[] = [
    {
        field: 'url_clearnet',
        label: 'URL (Clearnet)',
        placeholder: 'https://...',
        description: 'Normale Web-URL',
        type: 'url',
    },
    {
        field: 'url_onion',
        label: 'URL (Onion/Tor)',
        placeholder: 'http://...onion',
        description: 'Tor Hidden Service URL',
    },
    { field: 'url_i2p', label: 'URL (I2P)', placeholder: '...', description: 'I2P Adresse' },
    { field: 'url_pkdns', label: 'URL (pkdns)', placeholder: '...', description: 'Pkarr DNS Adresse' },
    { field: 'ip', label: 'IP Adresse', placeholder: '192.168.1.1', description: 'IP Adresse' },
];

/** `services.create` and `services.edit`: one form, the old `ServiceForm`. */
export default function ServicesForm({ seo, service, form: initial, urls }: ServicesFormProps) {
    const { status } = useShared();
    const form = useForm<ServiceFormValues>(initial);
    const { data, setData, errors, processing } = form;

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8">
                <Heading level={1} size="xl">
                    {service ? `Service bearbeiten: ${service.name}` : 'Service anlegen'}
                </Heading>

                <form
                    className="flex flex-col gap-10"
                    onSubmit={(submit) => {
                        submit.preventDefault();
                        if (service) form.put(urls.submit, { preserveScroll: true });
                        else form.post(urls.submit);
                    }}
                >
                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>Grundlegende Informationen</Legend>

                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            {service ? (
                                <Input
                                    label="ID"
                                    descriptionTrailing="System-generierte ID (nur lesbar)"
                                    value={String(service.id)}
                                    disabled
                                />
                            ) : null}
                            <Input
                                label="Name"
                                badge="*"
                                required
                                descriptionTrailing="Der Name des Services"
                                placeholder={service ? undefined : 'Name'}
                                value={data.name}
                                onChange={(change) => setData('name', change.target.value)}
                                error={errors.name}
                            />
                            <Select
                                label="Typ"
                                badge="*"
                                required
                                descriptionTrailing="Art des Services"
                                value={data.type ?? ''}
                                onValueChange={(value) => setData('type', (value || null) as ServiceType | null)}
                                error={errors.type}
                            >
                                <option value="">Bitte wählen</option>
                                {serviceTypes.map((type) => (
                                    <option key={type.value} value={type.value}>
                                        {type.label}
                                    </option>
                                ))}
                            </Select>
                            <Switch
                                label={service ? 'Anonym' : 'Anonym einstellen'}
                                description={
                                    service ? 'Service ohne Autorenangabe' : 'Service ohne Autorenangabe einstellen'
                                }
                                checked={data.anonymous}
                                onCheckedChange={(checked) => setData('anonymous', checked)}
                            />
                        </div>

                        <Textarea
                            label="Beschreibung"
                            descriptionTrailing="Kurze Beschreibung des Services"
                            rows={4}
                            value={data.intro ?? ''}
                            onChange={(change) => setData('intro', change.target.value)}
                            error={errors.intro}
                        />
                    </Fieldset>

                    <Fieldset disabled={processing} className="flex flex-col gap-6">
                        <Legend>URLs & Erreichbarkeit</Legend>

                        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            {addresses.map(({ field, label, placeholder, description, type }) => (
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
                            label="Kontaktinformation"
                            descriptionTrailing="Beliebige Kontaktinformationen (Signal, SimpleX, Email, etc.)"
                            rows={3}
                            placeholder="Signal: @username, SimpleX: https://..., Email: ..."
                            value={data.contact ?? ''}
                            onChange={(change) => setData('contact', change.target.value)}
                            error={errors.contact}
                        />
                    </Fieldset>

                    <div className="flex flex-col gap-4 border-t border-line pt-8 sm:flex-row sm:items-center sm:justify-between">
                        <Button variant="ghost" render={<Link href={urls.cancel} />}>
                            Abbrechen
                        </Button>
                        <div className="flex items-center gap-4">
                            {status ? <Text className="font-medium">{status}</Text> : null}
                            <Button variant="primary" type="submit">
                                {service ? 'Service aktualisieren' : 'Service erstellen'}
                            </Button>
                        </div>
                    </div>
                </form>
            </div>
        </PublicPage>
    );
}

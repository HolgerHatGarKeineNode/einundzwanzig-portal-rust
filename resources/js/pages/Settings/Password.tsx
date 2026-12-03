import { Button, Field, Input, Text } from '@fluxui-dev/react';
import { useForm, usePage } from '@inertiajs/react';

import { SettingsPage } from '@/layouts/settings-page';
import type { SettingsPasswordProps } from '@/types/pages/settings';

type Fields = 'current_password' | 'password' | 'password_confirmation';

const labels: Record<Fields, [string, string]> = {
    current_password: ['Aktuelles Passwort', 'current-password'],
    password: ['Neues Passwort', 'new-password'],
    password_confirmation: ['Passwort bestätigen', 'new-password'],
};

/** `settings.password`: reachable by URL only; the old navigation had its item commented out. */
export default function Password({ seo, nav, updateUrl }: SettingsPasswordProps) {
    const form = useForm<Record<Fields, string>>({ current_password: '', password: '', password_confirmation: '' });
    const saved = usePage().flash.status === 'password-updated';

    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading="Passwort aktualisieren"
            subheading="Stellen Sie sicher, dass Ihr Konto ein langes, zufälliges Passwort verwendet, um sicher zu bleiben"
        >
            <form
                className="flex flex-col gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(updateUrl, { preserveScroll: true, onFinish: () => form.reset() });
                }}
            >
                {(Object.keys(labels) as Fields[]).map((field) => (
                    <Field key={field}>
                        <Field.Label>{labels[field][0]}</Field.Label>
                        <Input
                            type="password"
                            name={field}
                            autoComplete={labels[field][1]}
                            required
                            value={form.data[field]}
                            onValueChange={(value) => form.setData(field, String(value))}
                            invalid={Boolean(form.errors[field])}
                        />
                        <Field.Error message={form.errors[field]} />
                    </Field>
                ))}
                <div className="flex items-center gap-4">
                    <Button type="submit" variant="primary" loading={form.processing}>
                        Speichern
                    </Button>
                    {saved ? <Text role="status">Gespeichert.</Text> : null}
                </div>
            </form>
        </SettingsPage>
    );
}

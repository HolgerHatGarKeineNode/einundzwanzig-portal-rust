import { Button, Field, Input, Text } from '@fluxui-dev/react';
import { useForm, usePage } from '@inertiajs/react';

import { SettingsPage } from '@/layouts/settings-page';
import { type Translate, useTranslator } from '@/lib/translation';
import type { SettingsPasswordProps } from '@/types/pages/settings';

type Fields = 'current_password' | 'password' | 'password_confirmation';

const labels = (t: Translate): Record<Fields, [string, string]> => ({
    current_password: [t('Current password'), 'current-password'],
    password: [t('New password'), 'new-password'],
    password_confirmation: [t('Confirm Password'), 'new-password'],
});

/** `settings.password`: reachable by URL only; the old navigation had its item commented out. */
export default function Password({ seo, nav, updateUrl }: SettingsPasswordProps) {
    const { t } = useTranslator();
    const form = useForm<Record<Fields, string>>({ current_password: '', password: '', password_confirmation: '' });
    const saved = usePage().flash.status === 'password-updated';

    return (
        <SettingsPage
            seo={seo}
            nav={nav}
            heading={t('Update password')}
            subheading={t('Ensure your account is using a long, random password to stay secure')}
        >
            <form
                className="flex flex-col gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(updateUrl, { preserveScroll: true, onFinish: () => form.reset() });
                }}
            >
                {(Object.entries(labels(t)) as [Fields, [string, string]][]).map(([field, [label, autoComplete]]) => (
                    <Field key={field}>
                        <Field.Label>{label}</Field.Label>
                        <Input
                            type="password"
                            name={field}
                            autoComplete={autoComplete}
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
                        {t('Save')}
                    </Button>
                    {saved ? <Text role="status">{t('Saved.')}</Text> : null}
                </div>
            </form>
        </SettingsPage>
    );
}

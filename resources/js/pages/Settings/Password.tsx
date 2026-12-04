import { Button, Field, Input, Text } from '@fluxui-dev/react';
import { LinkIcon } from '@fluxui-dev/react/icons';
import { useForm, usePage } from '@inertiajs/react';

import { PlateSwatch } from '@/components/plate';
import { SettingsPage } from '@/layouts/settings-page';
import { type Translate, useTranslator } from '@/lib/translation';
import type { SettingsPasswordProps } from '@/types/pages/settings';

type Fields = 'current_password' | 'password' | 'password_confirmation';

const labels = (t: Translate): Record<Fields, [string, string]> => ({
    current_password: [t('Current password'), 'current-password'],
    password: [t('New password'), 'new-password'],
    password_confirmation: [t('Confirm Password'), 'new-password'],
});

/**
 * `settings.password`: reachable by URL only; the old navigation had its item commented out. The old page showed the
 * form to every account, and for one that signs in with Nostr or Lightning it could never pass (`current_password`
 * has nothing to match). Such an account gets the plain fact and the page where its sign-in methods live instead.
 */
export default function Password({ seo, nav, updateUrl, hasPassword }: SettingsPasswordProps) {
    const { t } = useTranslator();

    if (!hasPassword) {
        return (
            <SettingsPage seo={seo} nav={nav} heading={t('Password')} pointTo={nav.linkIdentity}>
                <div
                    className="flex flex-col items-start gap-4 rounded-plate border border-line bg-surface-raised p-6"
                    data-testid="password-not-set"
                >
                    <p className="flex items-center gap-3 font-semibold text-ink">
                        <PlateSwatch domain="identity" className="size-5" />
                        {t('Your account has no password.')}
                    </p>
                    <Text className="max-w-prose text-ink">
                        {t(
                            'You sign in with Nostr or Lightning, so there is no password to change here. Your sign-in methods are under “Link accounts”.',
                        )}
                    </Text>
                    <Button href={nav.linkIdentity} icon={LinkIcon}>
                        {t('Konten verbinden')}
                    </Button>
                </div>
            </SettingsPage>
        );
    }

    return <PasswordForm seo={seo} nav={nav} updateUrl={updateUrl} />;
}

function PasswordForm({ seo, nav, updateUrl }: Omit<SettingsPasswordProps, 'hasPassword'>) {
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

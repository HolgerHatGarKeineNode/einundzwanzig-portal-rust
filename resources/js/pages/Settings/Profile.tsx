import { Button, Field, Heading, Input, Modal, Text } from '@fluxui-dev/react';
import { router, useForm, usePage } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { FlashToast } from '@/components/portal/flash-toast';
import { LanguageSelect } from '@/components/portal/language-select';
import { SettingsPage } from '@/layouts/settings-page';
import { useTranslator } from '@/lib/translation';
import type { SettingsProfileProps } from '@/types/pages/settings';

/**
 * `settings.profile` (`livewire/settings/profile.blade.php`): the name, the timezone chooser, the language selector
 * and account deletion. The old form also re-validated the hidden email; only the name was ever editable.
 */
export default function Profile({
    seo,
    nav,
    name,
    timezone,
    timezones,
    languages,
    updateUrl,
    timezoneUrl,
}: SettingsProfileProps) {
    const { t } = useTranslator();
    const form = useForm({ name });
    const saved = usePage().flash.status === 'profile-updated';

    return (
        <SettingsPage seo={seo} nav={nav} heading={t('Profile')} subheading={t('Update your name and email address')}>
            <FlashToast />
            <form
                className="flex flex-col gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(updateUrl, { preserveScroll: true });
                }}
            >
                <Field>
                    <Field.Label>{t('Name')}</Field.Label>
                    <Input
                        name="name"
                        autoComplete="name"
                        required
                        value={form.data.name}
                        onValueChange={(value) => form.setData('name', String(value))}
                        invalid={Boolean(form.errors.name)}
                    />
                    <Field.Error message={form.errors.name} />
                </Field>
                <div className="flex items-center gap-4">
                    <Button type="submit" variant="primary" loading={form.processing}>
                        {t('Save')}
                    </Button>
                    {saved ? <Text role="status">{t('Saved.')}</Text> : null}
                </div>
            </form>

            <div className="flex flex-col gap-2">
                <Combobox
                    label={t('Zeitzone')}
                    description={t('Wähle deine Zeitzone aus...')}
                    placeholder={t('Wähle deine Zeitzone...')}
                    value={timezone}
                    onValueChange={(value) => {
                        if (value) router.put(timezoneUrl, { timezone: value }, { preserveScroll: true });
                    }}
                >
                    {timezones.map((zone) => (
                        <Combobox.Option key={zone} value={zone}>
                            {zone}
                        </Combobox.Option>
                    ))}
                </Combobox>
            </div>

            <LanguageSelect languages={languages} />

            <DeleteAccount url={updateUrl} />
        </SettingsPage>
    );
}

function DeleteAccount({ url }: { url: string }) {
    const { t } = useTranslator();
    const form = useForm({ password: '' });

    return (
        <section
            className="mt-6 flex flex-col gap-4 border-t border-line pt-6"
            aria-labelledby="delete-account-heading"
        >
            <div className="flex flex-col gap-1">
                <Heading id="delete-account-heading" level={3} size="lg">
                    {t('Delete account')}
                </Heading>
                <Text>{t('Delete your account and all of its resources')}</Text>
            </div>
            <Modal.Trigger name="confirm-user-deletion">
                <Button variant="danger" className="self-start">
                    {t('Delete account')}
                </Button>
            </Modal.Trigger>
            <Modal name="confirm-user-deletion">
                <form
                    className="flex flex-col gap-6"
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.delete(url, { preserveScroll: true, onFinish: () => form.reset('password') });
                    }}
                >
                    <div className="flex flex-col gap-2">
                        <Heading size="lg">{t('Are you sure you want to delete your account?')}</Heading>
                        <Text>
                            {t(
                                'Once your account is deleted, all of its resources and data will be permanently deleted. Please enter your password to confirm you would like to permanently delete your account.',
                            )}
                        </Text>
                    </div>
                    <Field>
                        <Field.Label>{t('Password')}</Field.Label>
                        <Input
                            type="password"
                            name="password"
                            autoComplete="current-password"
                            value={form.data.password}
                            onValueChange={(value) => form.setData('password', String(value))}
                            invalid={Boolean(form.errors.password)}
                        />
                        <Field.Error message={form.errors.password} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Modal.Close>
                            <Button variant="ghost">{t('Cancel')}</Button>
                        </Modal.Close>
                        <Button type="submit" variant="danger" loading={form.processing}>
                            {t('Delete account')}
                        </Button>
                    </div>
                </form>
            </Modal>
        </section>
    );
}

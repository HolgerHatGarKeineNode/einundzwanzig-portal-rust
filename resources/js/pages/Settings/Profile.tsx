import { Button, Field, Heading, Input, Modal, Text } from '@fluxui-dev/react';
import { ClipboardDocumentIcon, KeyIcon } from '@fluxui-dev/react/icons';
import { router, useForm, usePage } from '@inertiajs/react';

import { Combobox } from '@/components/flux-gaps/combobox';
import { CopyCode } from '@/components/portal/copy-code';
import { FlashToast } from '@/components/portal/flash-toast';
import { LanguageSelect } from '@/components/portal/language-select';
import { SettingsPage } from '@/layouts/settings-page';
import { copyToClipboard } from '@/lib/clipboard';
import { useTranslator } from '@/lib/translation';
import type { SettingsProfileProps } from '@/types/pages/settings';

/**
 * `settings.profile` (`livewire/settings/profile.blade.php`): the name, the npub, the timezone chooser, the language
 * selector and account deletion. The old form also re-validated the hidden email; only the name was ever editable.
 */
export default function Profile({
    seo,
    nav,
    name,
    npub,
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

            <NostrKey npub={npub} linkIdentityUrl={nav.linkIdentity} />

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

/** The npub to hand to a meetup leader; an account without one is sent to "Konten verbinden". */
function NostrKey({ npub, linkIdentityUrl }: { npub: string | null; linkIdentityUrl: string }) {
    const { t } = useTranslator();

    return (
        <section className="flex flex-col gap-2" aria-labelledby="nostr-key-heading">
            <Heading id="nostr-key-heading" level={3} size="lg">
                {t('Dein Nostr-Schlüssel')}
            </Heading>
            {npub ? (
                <>
                    <Text>
                        {t(
                            'Dein öffentlicher Schlüssel (npub) — gefahrlos teilbar, zum Beispiel wenn dich jemand als Leader eines Meetups einsetzen möchte.',
                        )}
                    </Text>
                    <div className="flex items-start gap-2">
                        <CopyCode value={npub} data-testid="profile-npub" />
                        <Button
                            icon={ClipboardDocumentIcon}
                            aria-label={t('npub kopieren')}
                            onClick={() => copyToClipboard(npub, t)}
                        />
                    </div>
                </>
            ) : (
                <>
                    <Text>{t('Mit deinem Konto ist noch kein Nostr-Schlüssel verbunden.')}</Text>
                    <Button icon={KeyIcon} href={linkIdentityUrl} className="self-start">
                        {t('Nostr-Schlüssel verbinden')}
                    </Button>
                </>
            )}
        </section>
    );
}

function DeleteAccount({ url }: { url: string }) {
    const { t } = useTranslator();
    const form = useForm({ confirmation: '' });

    return (
        <section
            className="mt-6 flex flex-col gap-4 border-t border-line pt-6"
            aria-labelledby="delete-account-heading"
        >
            <div className="flex flex-col gap-1">
                <Heading id="delete-account-heading" level={3} size="lg">
                    {t('Delete account')}
                </Heading>
                <Text>{t('Permanently delete your account')}</Text>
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
                        form.delete(url, { preserveScroll: true });
                    }}
                >
                    <div className="flex flex-col gap-2">
                        <Heading size="lg">{t('Are you sure you want to delete your account?')}</Heading>
                        <Text>
                            {t(
                                'Once your account is deleted, your profile and personal settings are permanently removed. Meetups, events, cities and other content you created stay in the portal without an author.',
                            )}
                        </Text>
                    </div>
                    <Field>
                        <Field.Label>{t('Confirm')}</Field.Label>
                        <Field.Description>
                            {t('Type :word to confirm you would like to permanently delete your account.', {
                                word: t('DELETE'),
                            })}
                        </Field.Description>
                        <Input
                            name="confirmation"
                            autoComplete="off"
                            value={form.data.confirmation}
                            onValueChange={(value) => form.setData('confirmation', String(value))}
                            invalid={Boolean(form.errors.confirmation)}
                        />
                        <Field.Error message={form.errors.confirmation} />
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

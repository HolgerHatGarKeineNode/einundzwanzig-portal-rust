import { Button, Heading, Text } from '@fluxui-dev/react';
import { ArrowPathIcon } from '@fluxui-dev/react/icons';
import { Head, router } from '@inertiajs/react';

import { AuthShell } from '@/layouts/auth-shell';
import { useLoginPoll } from '@/lib/login-poll';
import { useTranslator } from '@/lib/translation';
import type { MobileLoginProps } from '@/types/pages/auth';

/**
 * `auth.mobile` (`livewire/auth/mobile-login.blade.php`): the app's browser sign-in. A guest scans or opens the
 * Lightning code, polled every four seconds; a signed-in user connects the app with one click or switches account.
 */
export default function MobileLogin({
    userName,
    deviceName,
    lnurl,
    qrCode,
    statusUrl,
    confirmUrl,
    switchAccountUrl,
}: MobileLoginProps) {
    const { t } = useTranslator();
    const completing = useLoginPoll(lnurl === null ? null : statusUrl);

    return (
        <AuthShell>
            <Head title={t('EINUNDZWANZIG')} />
            {userName !== null ? (
                <>
                    <Heading
                        level={1}
                        size="xl"
                        className="text-center font-display text-2xl font-bold tracking-display"
                    >
                        {t('Mit der App verbinden')}
                    </Heading>
                    <div className="flex flex-col items-center gap-4 rounded-plate border border-line p-6">
                        <Text className="text-center">
                            {t(
                                'Du bist als :name angemeldet. Möchtest du dieses Gerät (:device) mit deinem Konto verbinden?',
                                { name: userName, device: deviceName },
                            )}
                        </Text>
                        <Button variant="primary" className="w-full" onClick={() => router.post(confirmUrl)}>
                            {t('Verbinden')}
                        </Button>
                        <Button variant="ghost" className="w-full" onClick={() => router.post(switchAccountUrl)}>
                            {t('Mit anderem Konto anmelden')}
                        </Button>
                    </div>
                </>
            ) : (
                <>
                    <Heading
                        level={1}
                        size="xl"
                        className="text-center font-display text-2xl font-bold tracking-display"
                    >
                        {t('Login mit Lightning ⚡')}
                    </Heading>
                    <Text className="text-center">
                        {t('Scanne den Code mit deiner Lightning-Wallet oder öffne sie direkt.')}
                    </Text>
                    <a href={`lightning:${lnurl}`} className="mx-auto block bg-white p-4">
                        <img src={qrCode ?? ''} alt="qrcode" width={240} height={240} />
                    </a>
                    <div className="flex flex-col gap-2">
                        <Button variant="primary" href={`lightning:${lnurl}`}>
                            {t('Mit Lightning-Wallet öffnen')}
                        </Button>
                        <Button variant="ghost" onClick={() => router.reload()}>
                            {t('Neuen Code erzeugen')}
                        </Button>
                    </div>
                    {completing ? (
                        <p className="flex items-center justify-center gap-2 text-sm text-ink-muted">
                            <ArrowPathIcon className="size-4 animate-spin" aria-hidden="true" />
                            {t('Anmeldung wird abgeschlossen…')}
                        </p>
                    ) : null}
                </>
            )}
        </AuthShell>
    );
}

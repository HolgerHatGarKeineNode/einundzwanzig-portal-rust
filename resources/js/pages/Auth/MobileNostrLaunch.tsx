import { Button, Heading, Text } from '@fluxui-dev/react';
import { Head } from '@inertiajs/react';

import { AuthShell } from '@/layouts/auth-shell';
import { useTranslator } from '@/lib/translation';
import type { MobileNostrLaunchProps } from '@/types/pages/auth';

/**
 * `auth/mobile-nostr-launch.blade.php`: hands the kind-22242 event to Amber (NIP-55). Amber 6.2+ reads the signer
 * parameters from intent extras, which Chrome only sets through an `intent:` URL; the query stays on the data URI
 * for the web flow. Browsers dispatch the intent only from a user gesture, hence the button.
 */
export default function MobileNostrLaunch({ k1, callbackUrl }: MobileNostrLaunchProps) {
    const { t } = useTranslator();
    const launchSigner = () => {
        const event = {
            kind: 22242,
            created_at: Math.floor(Date.now() / 1000),
            content: '',
            tags: [['challenge', k1]],
        };
        const eventEnc = encodeURIComponent(JSON.stringify(event));
        const query =
            'compressionType=none&returnType=event&type=sign_event&appName=EINUNDZWANZIG&callbackUrl=' +
            encodeURIComponent(callbackUrl);

        window.location.href =
            `intent:${eventEnc}?${query}` +
            '#Intent;scheme=nostrsigner;category=android.intent.category.BROWSABLE' +
            ';S.type=sign_event;S.returnType=event;S.appName=EINUNDZWANZIG' +
            `;S.callbackUrl=${callbackUrl}` +
            ';end';
    };

    return (
        <AuthShell>
            <Head title={`${t('Anmeldung mit Nostr')} — EINUNDZWANZIG`} />
            <Heading level={1} size="xl" className="text-center font-display text-2xl font-bold tracking-display">
                {t('Anmeldung mit Nostr')}
            </Heading>
            <Text className="text-center">
                {t('Tippe auf den Button, um die Anmeldung mit deinem Nostr-Signer (z. B. Amber) zu signieren.')}
            </Text>
            <Button variant="primary" className="w-full" onClick={launchSigner}>
                {t('Mit Amber signieren')}
            </Button>
        </AuthShell>
    );
}

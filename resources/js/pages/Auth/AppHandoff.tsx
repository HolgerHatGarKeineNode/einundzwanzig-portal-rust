import { Button, Heading, Text } from '@fluxui-dev/react';
import { CheckCircleIcon } from '@fluxui-dev/react/icons';
import { Head } from '@inertiajs/react';

import { AuthShell } from '@/layouts/auth-shell';
import type { AppHandoffProps } from '@/types/pages/auth';

/**
 * `auth/app-handoff.blade.php`. No automatic redirect: a script navigation to a custom scheme makes Chrome ask
 * first, a tap opens the app directly. With verified App Links the app opens before this page loads.
 */
export default function AppHandoff({ deepLink }: AppHandoffProps) {
    return (
        <AuthShell>
            <Head title="Login bestätigt — EINUNDZWANZIG" />
            <CheckCircleIcon className="mx-auto size-12 text-success" aria-hidden="true" />
            <Heading level={1} size="xl" className="text-center">
                Login bestätigt
            </Heading>
            <Text className="text-center">Tippe auf den Button, um zurück zur EINUNDZWANZIG-App zu gelangen.</Text>
            <Button variant="primary" className="w-full" href={deepLink}>
                Zurück zur App
            </Button>
        </AuthShell>
    );
}

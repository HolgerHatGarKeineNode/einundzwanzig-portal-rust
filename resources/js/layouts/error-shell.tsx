import { Button, Heading, Text } from '@fluxui-dev/react';

import { Plate } from '@/components/plate';

/** The old portal's error phrases and their German from lang/de.json, until the translator bridge lands. */
const phrases: Record<number, [string, string]> = {
    401: ['Unauthorized', 'Nicht autorisiert'],
    402: ['Payment Required', 'Zahlung erforderlich'],
    403: ['Forbidden', 'Verboten'],
    404: ['Not Found', 'Nicht gefunden'],
    419: ['Page Expired', 'Seite abgelaufen'],
    429: ['Too Many Requests', 'Zu viele Anfragen'],
    500: ['Server Error', 'Interner Fehler'],
    503: ['Service Unavailable', 'Service nicht verfügbar'],
};

const german = new Map(Object.values(phrases));

type ErrorShellProps = { status: number; message: string };

/**
 * The error frame, after the old `components/layouts/error.blade.php` (title and message on a dark panel over a
 * full-bleed picture). The picture is now the client- or server-error plate; the panel is a scrim. Like the old
 * views, the message stands under the title even when the two read alike, so a 403's own reason is never lost.
 */
export function ErrorShell({ status, message }: ErrorShellProps) {
    const title = phrases[status]?.[1] ?? german.get(message) ?? message;
    const detail = german.get(message) ?? message;

    return (
        <Plate
            domain={status >= 500 ? 'serverError' : 'clientError'}
            className="flex min-h-dvh items-center justify-center p-4 sm:p-8"
        >
            <main className="plate-scrim flex w-full max-w-md flex-col items-start gap-4 p-6 shadow-plate sm:p-8">
                <p className="font-display text-6xl leading-none font-bold tracking-tight text-accent-content">
                    {status}
                </p>
                <Heading level={1} size="xl" className="font-display">
                    {title}
                </Heading>
                <Text size="lg" className="text-ink-muted">
                    {detail}
                </Text>
                <Button href="/" variant="primary">
                    Zur Startseite
                </Button>
            </main>
        </Plate>
    );
}

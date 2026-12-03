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

/** What to do next, for the codes a visitor meets; shown where the message would only repeat the title. */
const help: Record<number, string> = {
    403: 'Für diese Seite fehlen dir die Rechte.',
    404: 'Diese Seite gibt es unter dieser Adresse nicht. Prüfe den Link oder starte auf der Startseite neu.',
    419: 'Deine Sitzung ist abgelaufen. Lade die Seite neu und versuche es noch einmal.',
    429: 'Warte einen Moment und versuche es dann noch einmal.',
    500: 'Auf unserer Seite ist etwas schiefgegangen. Versuche es gleich noch einmal.',
    503: 'Das Portal wird gerade gewartet. Versuche es gleich noch einmal.',
};

type ErrorShellProps = { status: number; message: string };

/**
 * The error frame, after the old `components/layouts/error.blade.php` (title and message on a dark panel over a
 * full-bleed picture). The picture is now the client- or server-error gradient as a full-page fill; the panel is
 * a solid raised card on it. A message of its own (a 403's reason) stands under the title as in the old views; one
 * that only repeats the title ("Nicht gefunden" twice on a 404) gives way to a line on what to do next.
 */
export function ErrorShell({ status, message }: ErrorShellProps) {
    const title = phrases[status]?.[1] ?? german.get(message) ?? message;
    const said = german.get(message) ?? message;
    const detail = said === title ? help[status] : said;

    return (
        <Plate
            domain={status >= 500 ? 'serverError' : 'clientError'}
            className="flex min-h-dvh items-center justify-center p-4 sm:p-8"
        >
            <main className="flex w-full max-w-md flex-col items-start gap-4 rounded-plate bg-surface-raised p-8 text-ink shadow-plate sm:p-10">
                <p className="font-display text-6xl leading-none font-bold tracking-display text-accent-content">
                    {status}
                </p>
                <Heading level={1} size="xl" className="font-display">
                    {title}
                </Heading>
                {detail ? (
                    <Text size="lg" className="text-ink-muted">
                        {detail}
                    </Text>
                ) : null}
                <Button href="/" variant="primary">
                    Zur Startseite
                </Button>
            </main>
        </Plate>
    );
}

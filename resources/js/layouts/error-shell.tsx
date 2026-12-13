import { Button, Heading, Text } from '@fluxui-dev/react';

import { type Translate, useTranslator } from '@/lib/translation';

/** The old portal's error phrases, the message an error page carries for its status. */
const statusPhrases: Record<number, string> = {
    401: 'Unauthorized',
    402: 'Payment Required',
    403: 'Forbidden',
    404: 'Not Found',
    419: 'Page Expired',
    429: 'Too Many Requests',
    500: 'Server Error',
    503: 'Service Unavailable',
};

function phrases(t: Translate): Record<string, string> {
    return {
        Unauthorized: t('Unauthorized'),
        'Payment Required': t('Payment Required'),
        Forbidden: t('Forbidden'),
        'Not Found': t('Not Found'),
        'Page Expired': t('Page Expired'),
        'Too Many Requests': t('Too Many Requests'),
        'Server Error': t('Server Error'),
        'Service Unavailable': t('Service Unavailable'),
    };
}

/** The framework's `TokenMismatch`: a form whose CSRF check failed is refused with a `403` carrying this message. */
const tokenMismatch = 'CSRF token mismatch.';

/** What to do next, for the codes a visitor meets; shown where the message would only repeat the title. */
function help(status: number, expired: boolean, t: Translate): string | undefined {
    if (expired) {
        return t('Your session has expired. Reload the page and try again.');
    }
    switch (status) {
        case 403:
            return t('You lack the rights for this page.');
        case 404:
            return t('This page does not exist at this address. Check the link or start over on the home page.');
        case 419:
            return t('Your session has expired. Reload the page and try again.');
        case 429:
            return t('Wait a moment and then try again.');
        case 500:
            return t('Something went wrong on our side. Try again in a moment.');
        case 503:
            return t('The portal is under maintenance. Try again in a moment.');
    }
}

type ErrorShellProps = { status: number; message: string };

/**
 * The error frame, after the old `components/layouts/error.blade.php` (title and message on a dark panel over a
 * full-bleed picture). The picture gives way to the plain page surface; the panel is a solid raised card on it. A message of its own (a 403's reason) stands under the title as in the old views; an
 * empty one, or one that only repeats the title ("Nicht gefunden" twice on a 404), gives way to a line on what to do.
 */
export function ErrorShell({ status, message }: ErrorShellProps) {
    const { t } = useTranslator();
    const translated = phrases(t);
    const expired = status === 403 && message === tokenMismatch;
    const said = expired ? '' : (translated[message] ?? message);
    const title = expired ? translated['Page Expired'] : (translated[statusPhrases[status]] ?? said);
    // The message stands only when it says something the title does not: an empty one (a bare `abort(403)`) or one
    // that repeats the title ("Nicht gefunden" twice in the old views) gives way to the line on what to do next.
    const detail = said !== '' && said !== title ? said : help(status, expired, t);

    return (
        <div className="flex min-h-dvh items-center justify-center bg-surface p-4 sm:p-8">
            <main className="flex w-full max-w-md flex-col items-start gap-4 rounded-card bg-surface-raised p-8 text-ink shadow-raised sm:p-10">
                <p className="font-display text-6xl leading-none font-bold tracking-display text-accent-content">
                    {status}
                </p>
                <Heading level={1} size="xl" className="font-display text-2xl font-bold tracking-display">
                    {title}
                </Heading>
                {detail ? (
                    <Text size="lg" className="text-ink-muted">
                        {detail}
                    </Text>
                ) : null}
                <Button href="/" variant="primary">
                    {t('Zur Startseite')}
                </Button>
            </main>
        </div>
    );
}

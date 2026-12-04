import { Button, Heading, toast } from '@fluxui-dev/react';
import { ArrowPathIcon, BoltIcon, ClipboardIcon, CursorArrowRippleIcon } from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Callout } from '@/components/portal/callout';
import { Accordion } from '@/components/flux-gaps/accordion';
import { LanguageSelect } from '@/components/portal/language-select';
import { SeoHead } from '@/components/portal/seo-head';
import { AuthShell } from '@/layouts/auth-shell';
import { copyToClipboard } from '@/lib/clipboard';
import { useLoginPoll } from '@/lib/login-poll';
import { useTranslator } from '@/lib/translation';
import type { LoginProps } from '@/types/pages/auth';

type NostrSigner = { signEvent: (event: object) => Promise<unknown> };

declare global {
    interface Window {
        nostr?: NostrSigner;
    }
}

/** `nostrLogin.js` `showAuthError`: the same wording and the same two softened cases. */
function showAuthError(error: unknown) {
    let message =
        typeof error === 'string'
            ? error
            : error instanceof Error
              ? error.message
              : 'Authentication failed. Please try again.';
    let variant: 'danger' | 'warning' = 'danger';
    if (message.includes('incompatible') || message.includes('format')) {
        message = 'Wallet signature format incompatible. Please try a different wallet.';
        variant = 'warning';
    } else if (message.includes('expired') || message.includes('Session')) {
        message = 'Session expired. Please try again.';
        variant = 'warning';
    }

    toast({ heading: 'Authentication Error', text: message, variant, duration: 8000 });
}

/**
 * `auth.login` (`livewire/auth/login.blade.php` with `nostrLogin.js`): Nostr via a NIP-07 extension first, the
 * retiring Lightning login behind an accordion. Both pollers of the old page run every four seconds and pause
 * while a login is in flight, so no poll races the session change.
 */
export default function Login({
    seo,
    nostrChallenge,
    lnurl,
    qrCode,
    lightningStatusUrl,
    checkErrorUrl,
    nostrLoginUrl,
    k1,
    languages,
}: LoginProps) {
    const { t } = useTranslator();
    const [signing, setSigning] = useState(false);
    const completing = useLoginPoll(lightningStatusUrl, () => signing);

    useEffect(() => {
        const started = Date.now();
        let errorShown = false;

        const checkErrors = window.setInterval(async () => {
            if (errorShown) return;
            try {
                const response = await fetch(checkErrorUrl, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                    body: JSON.stringify({ k1, elapsed_seconds: Math.floor((Date.now() - started) / 1000) }),
                });
                if (!response.ok) return;
                const { error } = (await response.json()) as { error: string | null };
                if (error) {
                    showAuthError(error);
                    errorShown = true;
                }
            } catch (error) {
                console.error('Error checking for auth errors:', error);
            }
        }, 4000);

        return () => window.clearInterval(checkErrors);
    }, [checkErrorUrl, k1]);

    useEffect(() => {
        document.body.style.overflow = signing ? 'hidden' : '';
    }, [signing]);

    const fail = (message: string) => {
        showAuthError(message);
        setSigning(false);
    };

    const openNostrLogin = async () => {
        setSigning(true);
        if (!nostrChallenge) return fail('Login challenge missing. Please reload and try again.');
        if (!window.nostr || typeof window.nostr.signEvent !== 'function') {
            return fail('No Nostr signer found. Please install a Nostr browser extension.');
        }

        let signed: unknown;
        try {
            signed = await window.nostr.signEvent({
                kind: 22242,
                created_at: Math.floor(Date.now() / 1000),
                tags: [['challenge', nostrChallenge]],
                content: '',
            });
        } catch (error) {
            console.error('Nostr signEvent failed:', error);
            return fail('Could not sign Nostr login event. Please try again.');
        }

        let plain: unknown;
        try {
            // Extensions may return proxies (cloneInto); a JSON round-trip gives a plain object.
            plain = JSON.parse(JSON.stringify(signed));
        } catch (error) {
            console.error('Nostr signedEvent serialization failed:', error);
            return fail('Wallet returned an incompatible signature. Please try a different wallet.');
        }

        router.post(
            nostrLoginUrl,
            { signed_event: plain as Record<string, never> },
            {
                onError: (errors) => fail(Object.values(errors)[0] ?? 'Authentication failed. Please try again.'),
            },
        );
    };

    return (
        <>
            <SeoHead seo={seo} />
            <AuthShell>
                <Heading level={1} size="xl" className="text-center font-display text-2xl font-bold tracking-display">
                    {t('Willkommen zurück')}
                </Heading>
                <div className="flex flex-col gap-6">
                    <Button
                        variant="primary"
                        icon={signing ? ArrowPathIcon : CursorArrowRippleIcon}
                        disabled={signing}
                        aria-busy={signing}
                        onClick={() => void openNostrLogin()}
                        className="w-full"
                    >
                        {signing ? t('Signiere…') : t('Log in mit Nostr')}
                    </Button>
                    <Callout variant="warning" icon={BoltIcon}>
                        <Callout.Heading>{t('Lightning-Login wird abgelöst')}</Callout.Heading>
                        <Callout.Text>
                            {t(
                                'Melde dich hier noch einmal per Lightning an – danach führen wir dich automatisch durch die Verbindung mit Nostr. Deine Meetup-Leaderships bleiben dabei erhalten.',
                            )}
                        </Callout.Text>
                    </Callout>
                    <Accordion>
                        <Accordion.Item heading={t('Lightning-Login anzeigen')} level={2}>
                            <div className="flex flex-col gap-4 pt-2">
                                {/*
                                 * On a phone the wallet link is the one thing here that works (the QR needs a second
                                 * device), so it comes first and is the strongest control of this region: an outline
                                 * button on the control line (portal.css). Nostr above stays the one filled primary.
                                 */}
                                <Button icon={BoltIcon} href={`lightning:${lnurl}`} className="w-full font-semibold">
                                    {t('Click to connect')}
                                </Button>
                                {/*
                                 * OLD's markup (the QR wrapped in the same lightning: link), but out of the tab order
                                 * and the accessibility tree: "Click to connect" above is the same link with a name.
                                 */}
                                <a
                                    href={`lightning:${lnurl}`}
                                    tabIndex={-1}
                                    aria-hidden="true"
                                    className="mx-auto block bg-white p-4"
                                >
                                    <img src={qrCode} alt="qrcode" width={240} height={240} data-testid="login-qr" />
                                </a>
                                <Button variant="ghost" icon={ClipboardIcon} onClick={() => copyToClipboard(lnurl, t)}>
                                    {t('Copy')}
                                </Button>
                                {completing ? (
                                    <p className="flex items-center justify-center gap-2 text-sm text-ink-muted">
                                        <ArrowPathIcon className="size-4 animate-spin" aria-hidden="true" />
                                        {t('Anmeldung wird abgeschlossen…')}
                                    </p>
                                ) : null}
                            </div>
                        </Accordion.Item>
                    </Accordion>
                </div>
                <LanguageSelect languages={languages} />
            </AuthShell>
            {signing ? (
                <div
                    role="dialog"
                    aria-modal="true"
                    aria-busy="true"
                    aria-labelledby="nostr-login-progress-heading"
                    aria-describedby="nostr-login-progress-description"
                    onKeyDown={(event) => {
                        if (event.key === 'Escape' || event.key === 'Tab') event.preventDefault();
                    }}
                    className="fixed inset-0 z-[100] flex items-center justify-center bg-zinc-950/70 backdrop-blur-md"
                >
                    <div className="mx-4 w-full max-w-md rounded-plate bg-surface-raised px-8 py-10 text-center shadow-plate">
                        <ArrowPathIcon
                            className="mx-auto size-10 animate-spin text-accent-content"
                            aria-hidden="true"
                        />
                        <Heading id="nostr-login-progress-heading" size="lg" className="mt-6">
                            {t('Signiere mit deinem Nostr-Wallet')}
                        </Heading>
                        <p id="nostr-login-progress-description" className="mt-3 text-ink-muted">
                            {t(
                                'Bitte bestätige die Login-Anfrage in deiner Browser-Extension. Du wirst gleich automatisch weitergeleitet.',
                            )}
                        </p>
                        <p className="mt-6 text-sm text-ink-muted">{t('Schließe dieses Fenster nicht.')}</p>
                    </div>
                </div>
            ) : null}
        </>
    );
}

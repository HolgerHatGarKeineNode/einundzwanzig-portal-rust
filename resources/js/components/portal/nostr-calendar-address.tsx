import { Heading } from '@fluxui-dev/react';

import { PlateSwatch } from '@/components/plate';
import { useTranslator } from '@/lib/translation';
import type { NostrCalendarAddress as Address } from '@/types/pages/shared';

import { CopyCode } from './copy-code';

/**
 * The old `<x-nostr-calendar-address>`, three states: nothing when publishing is off, an explicit "not yet" while it
 * is on and nothing went out (issue #49), and the copyable address with its relays once it exists.
 * Nostr is the portal's identity layer, so both headings carry the identity plate (lantern-dusk) as a swatch.
 */
export function NostrCalendarAddress({ address }: { address: Address }) {
    const { t } = useTranslator();
    if (address === null) return null;

    if (address.state === 'pending') {
        return (
            <div data-testid="nostr-calendar-address-pending" className="col-span-full flex flex-col gap-1">
                <Heading level={3} size="base" className="flex items-center gap-2">
                    <PlateSwatch domain="identity" />
                    {t('Nostr (NIP-52)')}
                </Heading>
                <p className="text-sm text-ink-muted">
                    {t(
                        'Noch nicht auf Nostr veröffentlicht — hier erscheint die NIP-52-Adresse, sobald der Eintrag gesendet wurde.',
                    )}
                </p>
                {address.targetRelays.length > 0 ? (
                    <p className="text-sm text-ink-muted">
                        {t('Ziel-Relays:')} <span className="wrap-anywhere">{address.targetRelays.join(' · ')}</span>
                    </p>
                ) : null}
            </div>
        );
    }

    return (
        <div
            data-testid="nostr-calendar-address"
            data-nostr-kind={address.kind}
            className="col-span-full flex min-w-0 flex-col gap-2"
        >
            <Heading level={3} size="base" className="flex items-center gap-2">
                <PlateSwatch domain="identity" />
                {address.kind === 31924 ? t('Nostr-Kalender (NIP-52)') : t('Nostr-Termin (NIP-52)')}
            </Heading>
            <CopyCode value={address.naddr} />
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-ink-muted">
                <span>{t('Ansehen bei')}</span>
                {address.viewers.map((viewer) => (
                    <a
                        key={viewer.url}
                        href={viewer.url}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex min-h-6 items-center rounded-sm text-ink underline underline-offset-4 hover:decoration-accent-content"
                    >
                        {viewer.label}
                    </a>
                ))}
            </div>
            {address.relays.length > 0 ? (
                <p className="text-sm text-ink-muted">
                    {t('Veröffentlicht an:')} <span className="wrap-anywhere">{address.relays.join(' · ')}</span>
                </p>
            ) : null}
        </div>
    );
}

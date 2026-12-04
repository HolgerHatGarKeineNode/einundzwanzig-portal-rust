import { Card, Text } from '@fluxui-dev/react';

import { DomainIcon } from '@/components/page-header';
import { type Domain, domainIcons } from '@/design/domains';

import { Section } from './section';

/** Every domain with the icon its sidebar link, headings, badges and avatar placeholders carry. */
export function DomainIconSheet() {
    const domains = Object.keys(domainIcons) as Domain[];

    return (
        <Section id="symbole" title="Ein Symbol je Bereich">
            <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                {domains.map((domain) => (
                    <li key={domain}>
                        <Card size="sm" className="flex items-center gap-3">
                            <DomainIcon domain={domain} />
                            <span className="font-mono text-sm">{domain}</span>
                        </Card>
                    </li>
                ))}
            </ul>
        </Section>
    );
}

const roles = [
    ['surface', 'bg-surface', 'Seite'],
    ['surface-raised', 'bg-surface-raised', 'Karte'],
    ['surface-sunken', 'bg-surface-sunken', 'Mulde'],
    ['ink', 'bg-ink', 'Text'],
    ['ink-muted', 'bg-ink-muted', 'Text, leise'],
    ['line', 'bg-line', 'Trennlinie'],
    ['line-strong', 'bg-line-strong', 'Kontur'],
    ['accent', 'bg-accent', 'Akzent, Fläche'],
    ['accent-content', 'bg-accent-content', 'Akzent, Text'],
    ['success', 'bg-success', 'Erfolg'],
    ['warn', 'bg-warn', 'Warnung'],
    ['danger', 'bg-danger', 'Fehler'],
] as const;

export function Palette() {
    return (
        <Section id="farben" title="Farbrollen">
            <Text size="lg" className="max-w-prose text-ink-muted">
                Rollen, keine Rohwerte: dieselbe Klasse trägt im Hell- und im Dunkelmodus den passenden Wert. Die
                Kontrastpaare prüft <code className="font-mono">npm run contrast</code>.
            </Text>
            <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
                {roles.map(([token, swatch, label]) => (
                    <li key={token} className="flex flex-col gap-2">
                        <span className={`h-14 rounded-lg border border-line ${swatch}`} />
                        <span className="text-sm font-semibold">{label}</span>
                        <span className="font-mono text-xs text-ink-muted">{token}</span>
                    </li>
                ))}
            </ul>
        </Section>
    );
}

const sizes = [
    ['text-6xl', '60'],
    ['text-5xl', '48'],
    ['text-4xl', '36'],
    ['text-3xl', '30'],
    ['text-2xl', '24'],
    ['text-xl', '20'],
    ['text-lg', '18'],
    ['text-base', '16'],
    ['text-sm', '14'],
    ['text-xs', '12'],
] as const;

export function TypeSpecimen() {
    return (
        <Section id="schrift" title="Schrift">
            <div className="grid gap-6 lg:grid-cols-2">
                <Card size="sm" className="flex flex-col gap-2 overflow-hidden">
                    <Text className="text-sm text-ink-muted">Inconsolata 700: Überschriften, Daten, Zahlen</Text>
                    {sizes.slice(0, 6).map(([size, px]) => (
                        <p key={size} className={`font-display leading-[1.15] font-bold ${size} truncate`}>
                            21.000.000 <span className="text-sm font-normal text-ink-muted">{px}</span>
                        </p>
                    ))}
                </Card>
                <Card size="sm" className="flex flex-col gap-3">
                    <Text className="text-sm text-ink-muted">Inconsolata 400/500: Fließtext, Formulare, Labels</Text>
                    {sizes.slice(4).map(([size, px]) => (
                        <p key={size} className={size}>
                            Das nächste Meetup in deiner Nähe <span className="text-xs text-ink-muted">{px}</span>
                        </p>
                    ))}
                </Card>
            </div>
        </Section>
    );
}

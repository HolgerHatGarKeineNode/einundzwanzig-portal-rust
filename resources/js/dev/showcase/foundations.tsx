import { Card, Text } from '@fluxui-dev/react';
import { useEffect, useState } from 'react';

import { Plate } from '@/components/plate';
import { type Domain, plates, type TextureClass } from '@/design/plates';

import { Section } from './section';

export function PlateSheet() {
    const entries = Object.entries(plates) as Array<[Domain, (typeof plates)[Domain]]>;
    const stops = usePlateStops();

    return (
        <Section id="platten" title="Zwanzig Platten, zwanzig Zuhause">
            <ul className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
                {entries.map(([domain, entry]) => (
                    <li key={domain}>
                        <Card size="sm" className="flex h-full flex-col gap-3">
                            <Plate domain={domain} live className="h-40 rounded-lg" />
                            <div className="flex flex-col gap-1">
                                <Text variant="strong" className="text-base font-semibold">
                                    {entry.label}
                                </Text>
                                <Text className="font-mono text-sm text-ink-muted">
                                    {entry.plate} · {entry.texture} · {entry.param}
                                </Text>
                            </div>
                            <ol aria-label={`Farbstopps ${entry.plate}`} className="mt-auto flex gap-1">
                                {(stops[entry.plate] ?? []).map((hex, i) => (
                                    <li key={i} className="flex min-w-0 flex-1 flex-col gap-1">
                                        <span className="h-3 rounded-sm" style={{ backgroundColor: hex }} />
                                        <span className="truncate font-mono text-xs text-ink-muted">{hex}</span>
                                    </li>
                                ))}
                            </ol>
                        </Card>
                    </li>
                ))}
            </ul>
        </Section>
    );
}

/** Reads the stops from the CSS custom properties, so the sheet shows what the stylesheet ships. */
function usePlateStops(): Record<string, string[]> {
    const [stops, setStops] = useState<Record<string, string[]>>({});

    useEffect(() => {
        const style = getComputedStyle(document.documentElement);
        const read = Object.values(plates).map(({ plate }) => {
            const value = style.getPropertyValue(`--plate-${plate}`);
            return [plate, value.match(/#[0-9a-f]{6}/gi) ?? []] as const;
        });
        setStops(Object.fromEntries(read));
    }, []);

    return stops;
}

const mix: TextureClass[] = [
    'tx-hatching',
    'tx-ring-halftone',
    'tx-hex-dots',
    'tx-ascii',
    'tx-crt-scanlines',
    'tx-contour-bands',
];

export function TextureMix() {
    return (
        <Section id="mischen" title="Jede Textur auf jedem Verlauf">
            <Text size="lg" className="max-w-prose text-ink-muted">
                Die Textur ist eine eigene Ebene: weiße Tinte hellt auf, schwarze dunkelt ab. Deshalb passt jede auf
                jeden Verlauf, und ihre Periode ist ein Parameter (<code className="font-mono">[--tx-size:28px]</code>
                ).
            </Text>
            <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-6">
                {mix.map((texture) => (
                    <li key={texture} className="flex flex-col gap-2">
                        <Plate domain="courseEvents" texture={texture} className="h-24 rounded-lg" />
                        <Text className="font-mono text-sm text-ink-muted">{texture}</Text>
                    </li>
                ))}
                <li className="flex flex-col gap-2">
                    <Plate domain="courseEvents" texture="tx-hex-dots" className="h-24 rounded-lg [--tx-size:28px]" />
                    <Text className="font-mono text-sm text-ink-muted">tx-hex-dots · 28 px</Text>
                </li>
                <li className="flex flex-col gap-2">
                    <Plate domain="meetups" across className="h-24 rounded-lg" />
                    <Text className="font-mono text-sm text-ink-muted">plate-across</Text>
                </li>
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
                    <Text className="text-sm text-ink-muted">Inconsolata: Überschriften, Daten, Zahlen, Schlüssel</Text>
                    {sizes.slice(0, 6).map(([size, px]) => (
                        <p key={size} className={`font-display leading-[1.15] font-bold ${size} truncate`}>
                            21.000.000 <span className="text-sm font-normal text-ink-muted">{px}</span>
                        </p>
                    ))}
                </Card>
                <Card size="sm" className="flex flex-col gap-3">
                    <Text className="text-sm text-ink-muted">Atkinson Hyperlegible Next: Fließtext und Formulare</Text>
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

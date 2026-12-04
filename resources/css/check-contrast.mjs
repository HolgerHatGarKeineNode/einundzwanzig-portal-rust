/**
 * WCAG 2.2 AA contrast check of the design tokens in theme.css, light and dark: text pairs need 4.5:1 (1.4.3),
 * UI pairs 3:1 (1.4.11), icons included: an icon that carries meaning is a graphical object.
 *
 * A background written `layer@base` is the layer composited over the base, and chains: `a@b@c` is a over b over
 * c.
 *
 * Usage: npm run contrast [-- path/to/theme.css] — exits 1 when a required pair fails. "Flux default" rows report
 * Flux's own class choices with our ramp; they are information, not token pairs, and do not fail the run.
 */
import { readFileSync } from 'node:fs';

const css = readFileSync(process.argv[2] ?? new URL('./theme.css', import.meta.url), 'utf8');

function declarations(block) {
    return Object.fromEntries(
        [...block.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]),
    );
}

function blockAfter(marker) {
    const start = css.indexOf('{', css.indexOf(marker)) + 1;
    let depth = 1;
    let i = start;
    while (depth > 0) {
        if (css[i] === '{') depth++;
        if (css[i] === '}') depth--;
        i++;
    }
    return css.slice(start, i - 1);
}

const light = { '--color-white': '#ffffff', '--color-black': '#000000', ...declarations(blockAfter('@theme')) };
const dark = { ...light, ...declarations(blockAfter('.dark')) };

function resolve(tokens, value) {
    const ref = value.match(/^var\((--[\w-]+)\)$/);
    if (!ref) return value;
    if (!(ref[1] in tokens)) throw new Error(`Unknown token ${ref[1]}`);
    return resolve(tokens, tokens[ref[1]]);
}

function rgba(value) {
    const hex = value.match(/^#([0-9a-f]{6})$/i);
    if (hex) return [0, 2, 4].map((i) => parseInt(hex[1].slice(i, i + 2), 16)).concat(1);
    const fn = value.match(/^rgb\(\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)\s*(?:\/\s*([\d.]+))?\s*\)$/);
    if (fn) return [Number(fn[1]), Number(fn[2]), Number(fn[3]), fn[4] === undefined ? 1 : Number(fn[4])];
    throw new Error(`Not a colour: ${value}`);
}

function over([r, g, b, a], [br, bg, bb]) {
    return [r * a + br * (1 - a), g * a + bg * (1 - a), b * a + bb * (1 - a), 1];
}

function luminance([r, g, b]) {
    const lin = (c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function ratio(a, b) {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
}

const color = (tokens, name) => rgba(resolve(tokens, tokens[name] ?? name));

function background(tokens, name) {
    const layers = name.split('@').map((layer) => color(tokens, layer));
    return layers.reduceRight((base, layer) => over(layer, base));
}

/** [foreground, background, kind, note]; a background `a@b` is a composited over b. */
const shared = [
    ['--color-ink-subtle', '--color-sidebar', 'text', 'sidebar group heading'],
    ['--color-ink-muted', '--color-sidebar', 'aaa', 'sidebar item label'],
    ['--color-ink', '--color-surface', 'text'],
    ['--color-ink', '--color-surface-raised', 'text'],
    ['--color-ink', '--color-surface-sunken', 'text'],
    ['--color-ink-muted', '--color-surface', 'text'],
    ['--color-ink-muted', '--color-surface-raised', 'text'],
    ['--color-ink-muted', '--color-surface-sunken', 'text'],
    ['--color-accent-content', '--color-surface', 'text'],
    ['--color-accent-content', '--color-surface-raised', 'text'],
    ['--color-accent-foreground', '--color-accent', 'text'],
    ['--color-success', '--color-surface-raised', 'text'],
    ['--color-success', '--color-success-soft', 'text'],
    ['--color-warn', '--color-surface-raised', 'text'],
    ['--color-warn', '--color-warn-soft', 'text'],
    ['--color-danger', '--color-surface-raised', 'text'],
    ['--color-danger', '--color-danger-soft', 'text'],
    ['--color-line-strong', '--color-surface', 'ui'],
    ['--color-line-strong', '--color-surface-raised', 'ui'],
    ['--color-accent-content', '--color-surface', 'ui', 'focus ring'],
    ['--color-accent-content', '--color-surface-raised', 'ui', 'focus ring'],
    ['--color-accent-foreground', '--color-accent', 'ui', 'switch thumb, checkbox tick'],
    ['--color-white', '--color-red-500', 'text', 'Flux danger button'],
    ['--color-zinc-950', '--color-accent', 'text', 'KI-Assistent step number on its accent disc'],
    ['--color-surface', '--color-ink', 'text', 'selected service-type chip label on its ink fill'],
    ['--color-ink', '--color-surface', 'ui', 'selected service-type chip fill against the page'],
    ['--color-line-control', '--color-surface-raised', 'ui', 'service-type chip outline on its fill'],
    ['--color-line-control', '--color-surface', 'ui', 'service-type chip outline against the page'],
    ['--color-success', '--color-surface-raised', 'ui', 'docs box: success edge'],
    ['--color-warn', '--color-surface-raised', 'ui', 'docs box: warn edge'],
    ['--color-line-control', '--color-surface', 'ui', 'connector address field border'],
    ['--color-ink', '--color-warn-soft', 'text', 'warning callout text (.callout-warn)'],
    ['--color-ink', '--color-success-soft', 'text', 'success callout text (.callout-success)'],
    ['--color-ink', '--color-danger-soft', 'text', 'danger callout text (.callout-danger)'],
    ['--color-success', '--color-success-soft', 'ui', 'success callout edge and icon on its fill'],
    ['--color-danger', '--color-danger-soft', 'ui', 'danger callout edge and icon on its fill'],
    ['--color-warn', '--color-warn-soft', 'ui', 'warning callout edge and icon on its fill'],
    ['--color-white', '--color-zinc-950', 'text', 'welcome claim on the solid night panel'],
    ['--color-zinc-300', '--color-zinc-950', 'text', 'welcome subline on the solid night panel'],
    ['--color-ink-muted', '--color-sidebar', 'ui', 'sidebar nav icon'],
    ['--color-accent-content', '--color-sidebar', 'ui', 'current sidebar item: icon and marker'],
    ['--color-ink-muted', '--color-surface-raised', 'ui', 'heading icon, avatar placeholder icon on a card'],
    ['--color-ink-muted', '--color-surface-sunken', 'ui', 'date chip icon, empty-state icon on its well'],
    ['--color-ink', '--color-sidebar', 'text', 'sidebar nav label'],
    ['--color-ink-muted', '--color-surface-sunken', 'text', 'date chip on its sunken fill'],
    ['--color-success-ink', '--color-success-soft', 'aaa', 'success badge text and callout heading'],
    ['--color-warn-ink', '--color-warn-soft', 'aaa', 'warn badge text and callout heading'],
    ['--color-danger-ink', '--color-danger-soft', 'aaa', 'danger badge text and callout heading'],
    ['--color-accent-ink', '--color-accent-soft', 'aaa', 'accent badge text'],
    ['--color-neutral-ink', '--color-surface-sunken', 'aaa', 'neutral badge text'],
    ['--color-line-control', '--color-surface-raised', 'ui', 'outline button border on a card'],
    ['--color-line-control', '--color-surface', 'ui', 'outline button border on the page'],
];

/*
 * Form-control borders after fields.css (1.4.11), measured against both sides of the border: the field's own fill
 * and what surrounds the field. Light fields are white on a white card or the page. In dark, a Flux Card is not
 * surface-raised but white/10 over the page, and a field adds its own white/10 on top (measured in the browser).
 * The switch and the segmented radio follow the same overrides in fields.css; the sidebar is white in light and
 * zinc-950 in dark (app-shell.tsx).
 */
const w10 = 'rgb(255 255 255 / 0.1)';
// Flux's segmented track in light: zinc-800 at 5%.
const z5 = 'rgb(43 43 43 / 0.05)';
const fields = {
    light: [
        ['--color-ink-placeholder', '--color-white', 'text', 'input placeholder on a field'],
        ['--color-ink-muted', '--color-white', 'ui', 'native select chevron on a field'],
        ['--color-line-control', '--color-white', 'ui', 'field border on its fill and on a card'],
        ['--color-line-control', '--color-surface', 'ui', 'field border on the page'],
        ['--color-accent-content', '--color-white', 'ui', 'checked checkbox/radio edge on a card'],
        ['--color-line-control', '--color-white', 'ui', 'off switch: track outline and thumb on a card'],
        ['--color-ink', `${z5}@--color-surface-raised`, 'ui', 'selected segment fill on the segmented track (sidebar)'],
        ['--color-surface-raised', '--color-ink', 'text', 'selected segment label on its fill'],
    ],
    dark: [
        ['--color-ink-placeholder', `${w10}@--color-surface`, 'text', 'input placeholder on a field on the page'],
        ['--color-ink-placeholder', `${w10}@--color-surface-raised`, 'text', 'input placeholder on a field in a card'],
        ['--color-ink-muted', `${w10}@--color-surface-raised`, 'ui', 'native select chevron on a field in a card'],
        ['--color-line-control', `${w10}@${w10}@--color-surface`, 'ui', 'field border on its fill, field on a card'],
        ['--color-line-control', `${w10}@--color-surface`, 'ui', 'field border on a card / on its fill on the page'],
        ['--color-line-control', '--color-surface', 'ui', 'field border on the page'],
        ['--color-line-control', '--color-surface-raised', 'ui', 'field border on a raised surface'],
        ['--color-accent-content', `${w10}@--color-surface`, 'ui', 'checked checkbox/radio edge on a card'],
        ['--color-line-control', `${w10}@--color-surface`, 'ui', 'off switch: track outline and thumb on a card'],
        ['--color-ink', `${w10}@--color-zinc-950`, 'ui', 'selected segment fill on the segmented track (sidebar)'],
        ['--color-surface-raised', '--color-ink', 'text', 'selected segment label on its fill'],
    ],
};

const fluxDefaults = {
    light: [
        ['--color-red-500', '--color-white', 'text', 'Flux field error text-red-500'],
        ['--color-zinc-500', '--color-white', 'text', 'Flux text-zinc-500 (description) on a card'],
        ['--color-zinc-500', '--color-zinc-50', 'text', 'Flux text-zinc-500 on the page'],
        ['--color-zinc-400', '--color-white', 'ui', 'Flux text-zinc-400 (icons) on a card'],
        ['--color-zinc-200', '--color-white', 'ui', 'Flux input border-zinc-200, replaced by fields.css'],
        ['--color-zinc-300', '--color-white', 'ui', 'Flux checkbox border-zinc-300, replaced by fields.css'],
    ],
    dark: [
        ['--color-red-500', '--color-zinc-800', 'ui', 'Flux dark:data-invalid:border-red-500'],
        ['--color-zinc-400', '--color-zinc-800', 'text', 'Flux dark:text-zinc-400 on a card'],
        ['--color-zinc-400', '--color-zinc-900', 'text', 'Flux dark:text-zinc-400 on the page'],
        ['rgb(255 255 255 / 0.1)', '--color-zinc-800', 'ui', 'Flux input dark:border-white/10, replaced by fields.css'],
    ],
};

const minimum = { text: 4.5, ui: 3, aaa: 7 };
let failures = 0;

for (const [mode, tokens] of Object.entries({ light, dark })) {
    console.log(`\n${mode.toUpperCase()}`);
    const rows = [
        ...shared.map(([fg, bg, kind, note = '']) => [fg, bg, kind, note, true]),
        ...fields[mode].map(([fg, bg, kind, note]) => [fg, bg, kind, note, true]),
        ...fluxDefaults[mode].map(([fg, bg, kind, note]) => [fg, bg, kind, note, false]),
    ];

    for (const [fg, bg, kind, note = '', required] of rows) {
        const ground = background(tokens, bg);
        const value = ratio(over(color(tokens, fg), ground), ground);
        const pass = value >= minimum[kind];
        if (required && !pass) failures++;
        const verdict = pass ? 'pass' : required ? 'FAIL' : 'below (Flux default)';
        const label = `${fg.replace('--color-', '')} on ${bg.replace('--color-', '')}`;
        console.log(
            `  ${verdict.padEnd(20)} ${value.toFixed(2).padStart(5)}:1  ≥${minimum[kind]}  ${kind.padEnd(4)}  ${label}${note ? `  (${note})` : ''}`,
        );
    }
}

console.log(failures === 0 ? '\nAll required pairs pass.' : `\n${failures} required pair(s) fail.`);
process.exit(failures === 0 ? 0 : 1);

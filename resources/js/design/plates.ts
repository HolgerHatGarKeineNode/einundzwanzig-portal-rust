/**
 * Which plate stands for what. The gradients and textures themselves live in resources/css/plates.css; this file
 * only gives each of the 20 a home, so a page picks its plate by domain instead of by taste.
 *
 * Every plate is used exactly once. A new domain borrows a texture (`tx-*`) on its neighbour's gradient rather
 * than taking a plate that already means something else.
 */

export const plates = {
    hero: { plate: 'kyoto-dusk', texture: 'digits', param: 'cell 16 px', label: 'Startseite' },
    meetups: { plate: 'autumn-ridge', texture: 'diamond dots', param: 'cell 13 px', label: 'Meetups' },
    meetupEvents: { plate: 'persimmon-haze', texture: 'Bayer dither', param: '8×8 at 5 px', label: 'Meetup-Termine' },
    map: { plate: 'harbor-dawn', texture: 'ring halftone', param: 'cell 13 px', label: 'Karte' },
    cities: { plate: 'fuji-morning', texture: 'contour bands', param: 'band 5.5 %', label: 'Städte/Gebiete' },
    courses: { plate: 'yuzu-grove', texture: 'triangle dots', param: 'cell 18 px', label: 'Kurse' },
    courseEvents: { plate: 'low-tide', texture: 'wave lines', param: 'pitch 14 px', label: 'Kurstermine' },
    lecturers: { plate: 'moss-light', texture: 'engraving', param: '3 layers at 9 px', label: 'Dozenten' },
    services: { plate: 'tottori-dunes', texture: 'mezzotint', param: 'grain 4 px', label: 'Self Hosted Services' },
    dashboard: { plate: 'aurora-field', texture: 'LED matrix', param: 'pitch 13 px', label: 'Dashboard' },
    settings: { plate: 'kelp-forest', texture: 'fluted glass', param: 'rib 14 px', label: 'Einstellungen' },
    identity: { plate: 'lantern-dusk', texture: 'braille', param: 'dot pitch 7 px', label: 'Nostr & Identität' },
    auth: { plate: 'indigo-hour', texture: 'hatching', param: 'period 11 px', label: 'Anmeldung' },
    docs: { plate: 'cedar-smoke', texture: 'flow lines', param: 'spacing 12 px', label: 'API & Webhooks' },
    assistant: { plate: 'snow-country', texture: 'ascii', param: 'ramp .:-=+*#%@', label: 'KI-Assistent' },
    editorial: { plate: 'plum-ember', texture: 'pixel dither', param: 'cell 10 px', label: 'Redaktion' },
    board: { plate: 'sage-horizon', texture: 'hex dots', param: 'pitch 13 px', label: 'Vorstand' },
    empty: { plate: 'moon-haze', texture: 'film grain', param: '5 % lightness', label: 'Leere Zustände' },
    clientError: { plate: 'red-horizon', texture: 'halftone', param: '14 px at 45°', label: 'Fehler 4xx' },
    serverError: { plate: 'shrine-gate', texture: 'CRT scanlines', param: 'triad 18 px', label: 'Fehler 5xx' },
} as const;

export type Domain = keyof typeof plates;
export type PlateName = (typeof plates)[Domain]['plate'];

/**
 * Tailwind only generates classes it finds in the source, so the class names are spelled out in full here
 * rather than built as `plate-${name}`.
 */
export const plateClass: Record<PlateName, string> = {
    'indigo-hour': 'plate-indigo-hour',
    'cedar-smoke': 'plate-cedar-smoke',
    'moon-haze': 'plate-moon-haze',
    'kyoto-dusk': 'plate-kyoto-dusk',
    'harbor-dawn': 'plate-harbor-dawn',
    'moss-light': 'plate-moss-light',
    'yuzu-grove': 'plate-yuzu-grove',
    'aurora-field': 'plate-aurora-field',
    'sage-horizon': 'plate-sage-horizon',
    'kelp-forest': 'plate-kelp-forest',
    'low-tide': 'plate-low-tide',
    'fuji-morning': 'plate-fuji-morning',
    'snow-country': 'plate-snow-country',
    'lantern-dusk': 'plate-lantern-dusk',
    'tottori-dunes': 'plate-tottori-dunes',
    'autumn-ridge': 'plate-autumn-ridge',
    'persimmon-haze': 'plate-persimmon-haze',
    'plum-ember': 'plate-plum-ember',
    'shrine-gate': 'plate-shrine-gate',
    'red-horizon': 'plate-red-horizon',
};

export const textureClasses = [
    'tx-hatching',
    'tx-flow-lines',
    'tx-film-grain',
    'tx-digits',
    'tx-ring-halftone',
    'tx-engraving',
    'tx-triangle-dots',
    'tx-led-matrix',
    'tx-hex-dots',
    'tx-fluted-glass',
    'tx-wave-lines',
    'tx-contour-bands',
    'tx-ascii',
    'tx-braille',
    'tx-mezzotint',
    'tx-diamond-dots',
    'tx-bayer-dither',
    'tx-pixel-dither',
    'tx-crt-scanlines',
    'tx-halftone',
] as const;

export type TextureClass = (typeof textureClasses)[number];

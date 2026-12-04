import { Fragment, type ReactNode, createElement } from 'react';

import { useShared } from '@/lib/shared';

/**
 * The lines of `lang/` the frontend uses, as `HandleInertiaRequests` shares them for the request's locale (keys listed
 * in `lang/frontend-keys.json`). The server already resolved Laravel's lookup, so the client never needs a whole file:
 *
 * - `lines`: `__($key)` for the locale — the JSON line, else the `group.item` line of the locale or of the fallback
 *   locale. A key that resolves to itself is left out.
 * - `choices`: the line `trans_choice()` picks for a key the locale doesn't have (`Translator::localeForChoice`), taken
 *   from the fallback locale and counted by its plural rule.
 */
export type Translations = {
    locale: string;
    fallbackLocale: string;
    lines: Record<string, string>;
    choices: Record<string, string>;
};

export type Replace = Record<string, string | number>;

/** `t()` as `useTranslator()` returns it, for helpers outside a component that build translated text. */
export type Translate = (key: string, replace?: Replace) => string;

/** Laravel's `__($key, $replace)`: the line, or the key itself when there is none. */
export function translate(translations: Translations, key: string, replace: Replace = {}): string {
    return makeReplacements(translations.lines[key] || key, replace);
}

/**
 * Laravel's `trans_choice($key, $number, $replace)`: picks the segment of a `one|many` or `{0} none|[1,*] some` line
 * for `number` and replaces `:count` with it unless `replace` names a `count` of its own.
 */
export function translateChoice(
    translations: Translations,
    key: string,
    number: number,
    replace: Replace = {},
): string {
    const fallback = translations.choices[key];
    const [line, locale] =
        fallback === undefined
            ? [translations.lines[key] || key, translations.locale]
            : [fallback, translations.fallbackLocale];

    return makeReplacements(choose(line, number, locale), { count: number, ...replace });
}

/** `t()` and `tChoice()` bound to the current page's translations, and the locale they are in. */
export function useTranslator(): {
    t: Translate;
    tChoice: (key: string, number: number, replace?: Replace) => string;
    locale: string;
} {
    const { translations } = useShared();

    return {
        locale: translations.locale,
        t: (key, replace) => translate(translations, key, replace),
        tChoice: (key, number, replace) => translateChoice(translations, key, number, replace),
    };
}

/**
 * A translated line with elements in place of its placeholders, for sentences that wrap a value in markup:
 * `interpolate(t('pagination.showing'), { first: <strong>1</strong> })`. Text around the placeholders stays text.
 */
export function interpolate(line: string, nodes: Record<string, ReactNode>): ReactNode {
    const names = Object.keys(nodes).sort((a, b) => b.length - a.length);
    if (names.length === 0) return line;

    const parts = line.split(new RegExp(`:(${names.map(escapeRegExp).join('|')})`));

    return createElement(
        Fragment,
        null,
        ...parts.map((part, index) => (index % 2 === 1 ? createElement(Fragment, { key: index }, nodes[part]) : part)),
    );
}

/**
 * `Translator::makeReplacements`: `:name`, `:Name` and `:NAME` become the value, its capitalized and its uppercase form,
 * in one pass (PHP's `strtr`), longest placeholder first, and a replaced value is never scanned again.
 */
export function makeReplacements(line: string, replace: Replace): string {
    const pairs = new Map<string, string>();
    for (const [key, raw] of Object.entries(replace)) {
        const value = String(raw);
        pairs.set(`:${upperFirst(key)}`, upperFirst(value));
        pairs.set(`:${key.toUpperCase()}`, value.toUpperCase());
        pairs.set(`:${key}`, value);
    }
    if (pairs.size === 0) return line;

    const pattern = new RegExp(
        [...pairs.keys()]
            .sort((a, b) => b.length - a.length)
            .map(escapeRegExp)
            .join('|'),
        'g',
    );

    return line.replace(pattern, (match) => pairs.get(match) ?? match);
}

/**
 * `MessageSelector::choose`: an explicit `{n}` or `[from,to]` segment that matches wins (segments are not trimmed
 * before the check, as in PHP); otherwise the locale's plural rule picks a segment, falling back to the first.
 */
export function choose(line: string, number: number, locale: string): string {
    const segments = line.split('|');

    for (const segment of segments) {
        const value = extract(segment, number);
        if (value !== null) return value.trim();
    }

    const plain = segments.map((segment) => segment.replace(/^[{[][-?\d|*,.*]*[}\]]/, ''));
    const index = pluralIndex(locale, number);

    return plain.length === 1 || plain[index] === undefined ? plain[0] : plain[index];
}

/**
 * `MessageSelector::getPluralIndex` for the locales the portal serves (`LOCALES` in `src/localization`). Any other
 * locale takes the first segment, as Laravel's default does.
 */
export function pluralIndex(locale: string, number: number): number {
    const int = Math.trunc(number);
    switch (locale) {
        case 'de':
        case 'en':
        case 'es':
        case 'hu':
        case 'nl':
        case 'pt':
            return number === 1 ? 0 : 1;
        case 'cs':
            return number === 1 ? 0 : number >= 2 && number <= 4 ? 1 : 2;
        case 'lv':
            return number === 0 ? 0 : int % 10 === 1 && int % 100 !== 11 ? 1 : 2;
        case 'pl':
            return number === 1 ? 0 : int % 10 >= 2 && int % 10 <= 4 && (int % 100 < 12 || int % 100 > 14) ? 1 : 2;
        default:
            return 0;
    }
}

function extract(segment: string, number: number): string | null {
    const match = /^[{[]([-?\d|*,.*]*)[}\]]([\s\S]*)/.exec(segment);
    if (match === null) return null;

    const [, condition, value] = match;
    if (condition.includes(',')) {
        const [from, to] = condition.split(',', 2);
        if (to === '*' && number >= Number(from)) return value;
        if (from === '*' && number <= Number(to)) return value;
        if (number >= Number(from) && number <= Number(to)) return value;
    }

    return condition !== '' && Number(condition) === number ? value : null;
}

function upperFirst(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}

function escapeRegExp(value: string): string {
    return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

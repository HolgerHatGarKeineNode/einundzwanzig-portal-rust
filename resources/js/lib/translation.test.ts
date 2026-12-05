import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, test } from 'vite-plus/test';

import { type Translations, choose, makeReplacements, pluralIndex, translate, translateChoice } from './translation';
import { MANIFEST, collectKeys, manifestJson } from './translation-keys';
import { UNTRANSLATED, findLiterals, untranslated } from './translation-literals';

const lang = join(import.meta.dirname, '../../../lang');
const json = (file: string): Record<string, unknown> => JSON.parse(readFileSync(join(lang, file), 'utf8'));

describe('choose', () => {
    // Expected values are Laravel's `MessageSelector::choose` output (laravel/framework of the PHP portal).
    test.each([
        [':count Zusage|:count Zusagen', 0, 'de', ':count Zusagen'],
        [':count Zusage|:count Zusagen', 1, 'de', ':count Zusage'],
        [':count Zusage|:count Zusagen', 2, 'de', ':count Zusagen'],
        ['{0} none|[1,19] some|[20,*] many', 0, 'de', 'none'],
        ['{0} none|[1,19] some|[20,*] many', 1, 'de', 'some'],
        ['{0} none|[1,19] some|[20,*] many', 2, 'de', 'some'],
        ['{0} none|[1,19] some|[20,*] many', 25, 'de', 'many'],
        ['[*,0] below|{1} one|[2,*] more', 0, 'de', 'below'],
        ['[*,0] below|{1} one|[2,*] more', 1, 'de', 'one'],
        ['[*,0] below|{1} one|[2,*] more', 2, 'de', 'more'],
        ['[*,0] below|{1} one|[2,*] more', 25, 'de', 'more'],
        ['one|few|many', 0, 'en', 'few'],
        ['one|few|many', 1, 'en', 'one'],
        ['one|few|many', 2, 'en', 'few'],
        ['one|few|many', 5, 'en', 'few'],
        ['one|few|many', 12, 'en', 'few'],
        ['one|few|many', 21, 'en', 'few'],
        ['one|few|many', 22, 'en', 'few'],
        ['one|few|many', 112, 'en', 'few'],
        ['one|few|many', 0, 'cs', 'many'],
        ['one|few|many', 1, 'cs', 'one'],
        ['one|few|many', 2, 'cs', 'few'],
        ['one|few|many', 4, 'cs', 'few'],
        ['one|few|many', 5, 'cs', 'many'],
        ['one|few|many', 12, 'cs', 'many'],
        ['one|few|many', 21, 'cs', 'many'],
        ['one|few|many', 22, 'cs', 'many'],
        ['one|few|many', 112, 'cs', 'many'],
        ['only', 1, 'cs', 'only'],
        ['only', 5, 'cs', 'only'],
        ['one|few|many', 0, 'lv', 'one'],
        ['one|few|many', 1, 'lv', 'few'],
        ['one|few|many', 2, 'lv', 'many'],
        ['one|few|many', 5, 'lv', 'many'],
        ['one|few|many', 12, 'lv', 'many'],
        ['one|few|many', 21, 'lv', 'few'],
        ['one|few|many', 22, 'lv', 'many'],
        ['one|few|many', 112, 'lv', 'many'],
        ['one|few|many', 0, 'pl', 'many'],
        ['one|few|many', 1, 'pl', 'one'],
        ['one|few|many', 2, 'pl', 'few'],
        ['one|few|many', 4, 'pl', 'few'],
        ['one|few|many', 5, 'pl', 'many'],
        ['one|few|many', 12, 'pl', 'many'],
        ['one|few|many', 21, 'pl', 'many'],
        ['one|few|many', 22, 'pl', 'few'],
        ['one|few|many', 112, 'pl', 'many'],
    ])('%s with %d in %s', (line, number, locale, expected) => {
        expect(choose(line, number, locale)).toBe(expected);
    });
});

describe('pluralIndex', () => {
    // `MessageSelector::getPluralIndex` of the PHP portal's laravel/framework, for each of its nine locales.
    const numbers = [0, 1, 2, 3, 4, 5, 11, 12, 21, 22, 25, 101, 112];
    test.each([
        ['cs', [2, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2]],
        ['de', [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]],
        ['en', [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]],
        ['es', [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]],
        ['hu', [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]],
        ['lv', [0, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 1, 2]],
        ['nl', [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]],
        ['pl', [2, 0, 1, 1, 1, 2, 2, 2, 2, 1, 2, 2, 2]],
        ['pt', [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]],
    ])('%s', (locale, indexes) => {
        expect(numbers.map((number) => pluralIndex(locale, number))).toEqual(indexes);
    });
});

describe('makeReplacements', () => {
    test('replaces the plain, capitalized and uppercase placeholder', () => {
        expect(makeReplacements(':name hat :count Zusagen, :NAME, :Name', { name: 'anna', count: 3 })).toBe(
            'anna hat 3 Zusagen, ANNA, Anna',
        );
    });

    test('prefers the longest placeholder', () => {
        expect(makeReplacements(':a :ab :abc', { a: 'x', ab: 'y', abc: 'z' })).toBe('x y z');
    });

    test('never scans a replaced value again', () => {
        expect(makeReplacements(':name', { name: ':count', count: 5 })).toBe(':count');
    });
});

const translations: Translations = {
    locale: 'cs',
    fallbackLocale: 'en',
    lines: { Login: 'Přihlášení', ':count Event|:count Events': ':count událost|:count události|:count událostí' },
    choices: { ':count Nutzer|:count Nutzer': ':count user|:count users' },
};

describe('translate', () => {
    test('returns the line with its replacements', () => {
        expect(translate(translations, 'Login')).toBe('Přihlášení');
    });

    test('returns the key when the locale has no line', () => {
        expect(translate(translations, 'Hallo :name', { name: 'Anna' })).toBe('Hallo Anna');
    });
});

describe('translateChoice', () => {
    test('counts by the plural rule of the locale', () => {
        expect(translateChoice(translations, ':count Event|:count Events', 3)).toBe('3 události');
        expect(translateChoice(translations, ':count Event|:count Events', 5)).toBe('5 událostí');
    });

    test('counts a key the locale lacks in the fallback locale', () => {
        expect(translateChoice(translations, ':count Nutzer|:count Nutzer', 3)).toBe('3 users');
    });

    test.each(['cs', 'lv', 'pl'])('counts a key only English has by the English rule in %s', (locale) => {
        const englishOnly: Translations = {
            locale,
            fallbackLocale: 'en',
            lines: {},
            choices: { 'city|cities': 'city|cities', ':count city|:count cities': ':count city|:count cities' },
        };

        expect(translateChoice(englishOnly, ':count city|:count cities', 5)).toBe('5 cities');
        expect(translateChoice(englishOnly, 'city|cities', 5)).toBe('cities');
    });

    test('lets an explicit count win over the number', () => {
        expect(translateChoice(translations, ':count Event|:count Events', 1, { count: 'ein' })).toBe('ein událost');
    });
});

describe('frontend keys', () => {
    test('lang/frontend-keys.json lists the keys the source uses', () => {
        expect(readFileSync(MANIFEST, 'utf8'), 'run `npm run i18n:keys`').toBe(manifestJson(collectKeys()));
    });

    test('rejects a key that is not a string literal', () => {
        const dir = mkdtempSync(join(tmpdir(), 'keys-'));
        writeFileSync(join(dir, 'page.tsx'), "const key = 'Login';\nt(key);\n");

        expect(() => collectKeys(dir)).toThrow('Translation keys must be string literals');
    });

    test('every key has a German and an English line or is a group line', () => {
        const de = json('de.json');
        const en = json('en.json');
        const groups = Object.fromEntries(
            readdirSync(join(lang, 'en')).map((file) => [file.replace(/\.json$/, ''), json(`en/${file}`)]),
        );
        const groupLine = (key: string) =>
            key
                .split('.')
                .reduce<unknown>((value, segment) => (value as Record<string, unknown> | undefined)?.[segment], groups);
        const { keys, choiceKeys } = collectKeys();

        const missing = [...keys, ...choiceKeys].filter(
            (key) => !(key in de && key in en) && typeof groupLine(key) !== 'string',
        );

        expect(missing).toEqual([]);
    });

    // The PHP app's `LangCodeCoverageTest` (#38): a JSON line has no fallback locale, so a locale without the key shows
    // the key itself, German for a German key. Every locale carries every key, at least in English; only de.json
    // leaves a German key's value empty. A choice key may be missing: `trans_choice` then counts it in the fallback
    // locale by its plural rule (`localeForChoice`), where an English line would count by the locale's own rule.
    test('every locale file carries the keys of en.json, each with a value', () => {
        const { choiceKeys } = collectKeys();
        const en = Object.keys(json('en.json')).filter((key) => !choiceKeys.includes(key));
        const gaps = readdirSync(lang)
            .filter((file) => /^[a-z]{2}\.json$/.test(file))
            .flatMap((file) => {
                const lines = json(file);
                return en
                    .filter((key) => !(key in lines) || (file !== 'de.json' && lines[key] === ''))
                    .map((key) => `${file}: ${key}`);
            });

        expect(gaps).toEqual([]);
    });
});

describe('untranslated text', () => {
    const found = findLiterals();

    test('every user-visible literal goes through t() or is listed with its reason', () => {
        const literals = untranslated(found).map(({ file, line, where, text }) => `${file}:${line} ${where}: ${text}`);

        expect(literals).toEqual([]);
    });

    test('every listed literal still occurs', () => {
        const texts = new Set(found.map(({ where, text }) => `${where}: ${text}`));

        expect(Object.keys(UNTRANSLATED).filter((text) => !texts.has(text))).toEqual([]);
    });

    test('follows literals into props, object values, fallbacks, callbacks, assignments and confirm messages', () => {
        const dir = mkdtempSync(join(tmpdir(), 'literals-'));
        writeFileSync(
            join(dir, 'page.tsx'),
            [
                "const question = 'Webhook wirklich löschen?';",
                "const links = [{ href: '/a', label: 'Startseite' }];",
                'export const Page = ({ name }: { name?: string }) => (',
                '    <Button title="Speichern" aria-label={`Lösche ${name}`} onClick={() => confirm(\'Wirklich?\') && window.confirm(question)}>',
                "        Abbrechen {name ? 'ja' : t('Nein')}",
                '        <Input placeholder={t(\'Suche\')} label="https://example.com" value={name ?? \'Unbekannt\'} className="flex gap-2" />',
                '        {links.map(({ href, label }) => <a key={href} href={href}>{label}</a>)}',
                '    </Button>',
                ');',
                'export const Tail = () => {',
                "    let s = '';",
                "    s += 'Mehr';",
                '    return <p>{s}</p>;',
                '};',
            ].join('\n'),
        );

        expect(untranslated(findLiterals(dir)).map(({ line, where, text }) => `${line} ${where}: ${text}`)).toEqual([
            '1 confirm(): Webhook wirklich löschen?',
            '2 expression: Startseite',
            '4 title: Speichern',
            '4 aria-label: Lösche …',
            '4 confirm(): Wirklich?',
            '5 text: Abbrechen',
            '5 expression: ja',
            '6 label: https://example.com',
            '6 value: Unbekannt',
            '12 expression: Mehr',
        ]);
    });
});

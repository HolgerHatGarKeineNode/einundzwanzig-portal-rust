// @vitest-environment happy-dom
// A `.ts` file with `createElement`: a `.test.tsx` under `pages/` would match the Inertia page glob and ship.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, test, vi } from 'vitest';

import type { LecturerRow } from '@/types/pages/courses';

import { Row } from './Index';

const translations = vi.hoisted(() => ({
    locale: 'de',
    fallbackLocale: 'en',
    lines: {} as Record<string, string>,
    choices: {},
}));

vi.mock('@/lib/shared', () => ({ useShared: () => ({ status: null, translations }) }));

declare global {
    var IS_REACT_ACT_ENVIRONMENT: boolean;
}
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const lecturer = (courses_count: number): LecturerRow => ({
    id: 1,
    name: 'Ada',
    avatar: null,
    active: true,
    next_event: null,
    more_events: 0,
    courses_count,
    website: null,
    twitter_username: null,
    nostr: null,
    edit_url: null,
});

/** The course badge of a row, in `locale` with its real `lang/<locale>.json` lines. */
function badge(locale: string, courses: number): string {
    translations.locale = locale;
    translations.lines = JSON.parse(readFileSync(join(import.meta.dirname, `../../../../lang/${locale}.json`), 'utf8'));
    const table = document.createElement('table');
    const body = table.appendChild(document.createElement('tbody'));
    const root = createRoot(body);
    act(() => root.render(createElement(Row, { lecturer: lecturer(courses), actions: false })));
    const text = body.querySelectorAll('td')[2].textContent ?? '';
    act(() => root.unmount());

    return text;
}

test('the course count agrees with its noun, as OLD\'s "1 Kurse" did not', () => {
    expect(badge('de', 1)).toBe('1 Kurs');
    expect(badge('de', 3)).toBe('3 Kurse');
    expect(badge('en', 1)).toBe('1 course');
    expect(badge('en', 0)).toBe('0 courses');
    expect(badge('cs', 3)).toBe('3 kurzy');
    expect(badge('cs', 5)).toBe('5 kurzů');
    expect(badge('pl', 22)).toBe('22 kursy');
    expect(badge('lv', 21)).toBe('21 kurss');
});

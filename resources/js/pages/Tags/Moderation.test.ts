// @vitest-environment happy-dom
// A `.ts` file with `createElement`: a `.test.tsx` under `pages/` would match the Inertia page glob and ship.
import { act, createElement, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, test, vi } from 'vitest';

import type { ModerationLanguage } from '@/types/pages/tags';

import { editorFields, TagEditor } from './Moderation';

vi.mock('@/lib/shared', () => ({
    useShared: () => ({
        status: null,
        translations: { locale: 'de', fallbackLocale: 'en', lines: {}, choices: {} },
    }),
}));

declare global {
    var IS_REACT_ACT_ENVIRONMENT: boolean;
}
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const locales = ['de', 'en', 'cs'];
const icons = ['tag', 'microphone'];

const suggestion = {
    id: 7,
    name: 'Vortrag',
    type: 'meetup_event',
    icon: 'microphone',
    commitment: false,
    names: { de: 'Vortrag', en: 'Talk' },
    descriptions: { de: 'Deutscher Text.', cs: 'Český text.' },
    creator: null,
    createdAt: null,
};

test('a suggestion opens with its stored names and the edited language’s description', () => {
    expect(editorFields(suggestion, 'cs', locales, icons)).toEqual({
        icon: 'microphone',
        description: 'Český text.',
        names: { de: 'Vortrag', en: 'Talk', cs: '' },
    });
    expect(editorFields(suggestion, 'en', locales, icons).description).toBe('');
});

test('an icon outside the list opens as the plain tag', () => {
    expect(editorFields({ icon: 'unknown', names: {}, descriptions: {} }, 'de', locales, icons).icon).toBe('tag');
});

test('the language switch reloads the stored description of the chosen language, as `updatedEditLocale` did', () => {
    const languages: ModerationLanguage[] = locales.map((code) => ({ code, name: code, flag: null }));
    function Editor() {
        const [editLocale, setEditLocale] = useState('de');

        return createElement(TagEditor, {
            tag: suggestion,
            url: '/de/tags/moderation/7',
            editLocale,
            onEditLocaleChange: setEditLocale,
            locales,
            languages,
            icons,
            onClose: () => {},
        });
    }
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() => root.render(createElement(Editor)));
    const description = () =>
        container.querySelector<HTMLTextAreaElement>(
            '[data-testid="description-input"] textarea, textarea[data-testid="description-input"]',
        )?.value;
    const switchTo = (code: string) =>
        act(() => container.querySelector<HTMLButtonElement>(`[data-testid="locale-button-${code}"]`)?.click());

    expect(description()).toBe('Deutscher Text.');
    switchTo('cs');
    expect(description()).toBe('Český text.');
    // A language without a stored text opens empty rather than keeping the other language's text.
    switchTo('en');
    expect(description()).toBe('');

    act(() => root.unmount());
    container.remove();
    // The first render imports Flux and React DOM: 11 s measured beside a parallel cargo build.
}, 20_000);

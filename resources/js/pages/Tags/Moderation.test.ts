import { expect, test } from 'vitest';

import { editorFields } from './Moderation';

const locales = ['de', 'en', 'cs'];
const icons = ['tag', 'microphone'];

test('a suggestion opens with its stored names and the edited language’s description', () => {
    const suggestion = {
        icon: 'microphone',
        names: { de: 'Vortrag', en: 'Talk' },
        descriptions: { de: 'Deutscher Text.', cs: 'Český text.' },
    };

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

import { expect, test } from 'vitest';

import { groupConflicts, type TagPickerOption } from './tag-picker';

const option = (id: number, name: string, groups: string[]): TagPickerOption => ({
    id,
    name,
    featured: true,
    pending: false,
    substitutedLocale: null,
    aliases: [],
    description: '',
    descriptionSubstitutedLocale: null,
    commitment: false,
    groups,
    familyHint: false,
});

const t = (key: string, replace?: Record<string, string | number>) =>
    Object.entries(replace ?? {}).reduce((text, [name, value]) => text.replace(`:${name}`, String(value)), key);

test('one tag of a group raises no hint', () => {
    expect(groupConflicts([option(1, 'Vortrag', ['format']), option(2, 'Workshop', [])], t)).toEqual([]);
});

test('two tags of a group are named in option order, with the phrasing of their group', () => {
    const talk = option(1, 'Vortrag', ['format']);
    const meetup = option(2, 'Stammtisch', ['format']);
    const beginners = option(3, 'Einsteiger', ['niveau']);
    const advanced = option(4, 'Fortgeschrittene', ['niveau']);

    expect(groupConflicts([advanced, talk, beginners, meetup], t)).toEqual([
        {
            group: 'format',
            message:
                '„Vortrag + Stammtisch“ gleichzeitig? Das passt nur, wenn das Programm beides bewusst anbietet — prüfe die Format-Tags.',
        },
        {
            group: 'niveau',
            message:
                '„Fortgeschrittene + Einsteiger“ gleichzeitig? Wähle eine Zielgruppen-Stufe oder beschreibe getrennte Programmteile im Eventtext.',
        },
    ]);
});

test('a group without its own phrasing gets the generic one rather than silence', () => {
    expect(groupConflicts([option(1, 'Vortrag', ['topic']), option(2, 'Stammtisch', ['topic'])], t)).toEqual([
        { group: 'topic', message: '„Vortrag + Stammtisch“ gleichzeitig gewählt — prüfe, ob das beabsichtigt ist.' },
    ]);
});

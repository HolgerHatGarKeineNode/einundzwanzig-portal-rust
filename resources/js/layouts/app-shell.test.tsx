import { expect, test } from 'vitest';

import type { LedMeetup } from '@/types/pages/shared';

import { currentSection } from './app-shell';

const meetup = (current: boolean): LedMeetup => ({
    name: 'Einundzwanzig Franken',
    short_name: 'Franken',
    url: 'http://portal.test/de/meetup/franken',
    current,
});

test('a meetup page lights the meetup list when the visitor leads no meetup on it', () => {
    expect(currentSection('/de/meetup/franken', [])).toBe('meetups');
    expect(currentSection('/de/meetup/franken', [meetup(false)])).toBe('meetups');
});

// The old sidebar lit "Meetups" only on the list; on a led meetup's page only that meetup's own item was current.
test("a led meetup's own page lights its item alone", () => {
    expect(currentSection('/de/meetup/franken', [meetup(true)])).toBeNull();
});

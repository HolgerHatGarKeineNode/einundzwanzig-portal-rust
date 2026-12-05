// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, test, vi } from 'vitest';

import type { LedMeetup } from '@/types/pages/shared';

import { AppShell, currentSection } from './app-shell';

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

const visit = vi.hoisted(() => vi.fn());
const put = vi.hoisted(() => vi.fn());
// The server shares the timezone chooser with signed-in users only.
const member = vi.hoisted(() => ({ timezone: null as string | null }));

vi.mock('@inertiajs/react', async (importOriginal) => ({
    ...(await importOriginal<typeof import('@inertiajs/react')>()),
    router: { visit, put, delete: vi.fn() },
    usePage: () => ({ url: '/de/by/meetups', props: {}, flash: {} }),
    // An anchor with every attribute the caller (or a Flux `render` merge) hands it, minus Inertia's own options, and
    // marked so a test can tell a router visit from a plain link.
    Link: ({ method: _verb, ...anchor }: { method?: string } & Record<string, unknown>) => (
        <a data-router-link {...anchor} />
    ),
}));
vi.mock('@/lib/shared', () => ({
    useShared: () => ({
        auth: { user: null },
        ledMeetups: [],
        meetupPrivacyHint: null,
        langCountry: 'de-DE',
        loginUrl: '/login',
        translations: { locale: 'de', fallbackLocale: 'en', lines: {}, choices: {} },
        languageOptions: [
            { value: 'de-DE', label: 'Deutsch (DE)', url: '/change_lang_country/de-DE' },
            { value: 'de-AT', label: 'Deutsch (AT)', url: '/change_lang_country/de-AT' },
        ],
        countryOptions: [
            { code: 'de', name: 'Deutschland', flag: '/vendor/blade-flags/country-de.svg' },
            { code: 'at', name: 'Österreich', flag: '/vendor/blade-flags/country-at.svg' },
        ],
        countrySwitchUrl: '/{country}/meetups',
        userTimezone: member.timezone,
        timezoneOptions: member.timezone ? ['Europe/Berlin', 'Europe/Vienna'] : [],
    }),
}));

declare global {
    var IS_REACT_ACT_ENVIRONMENT: boolean;
}
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
    document.body.innerHTML = '';
    visit.mockClear();
    put.mockClear();
    member.timezone = null;
});

function renderShell(user: { name: string } | null = null) {
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() =>
        root.render(
            <AppShell country="de" user={user}>
                page
            </AppShell>,
        ),
    );
    return { container, root };
}

const labelled = (container: HTMLElement, text: string) =>
    [...container.querySelectorAll('label')].find((label) => label.textContent === text);

// The first render loads the Flux combobox and select chunks; under a parallel full run that alone passed 5 s.
test(
    'the sidebar carries the country chooser and the language selector under the old headings',
    { timeout: 20_000 },
    () => {
        const { container, root } = renderShell();

        const countryLabel = labelled(container, 'Land auswählen');
        const languageLabel = labelled(container, 'Sprache wechseln');
        expect(countryLabel).toBeDefined();
        expect(languageLabel).toBeDefined();
        expect(container.querySelector('[role="region"]')?.contains(countryLabel!)).toBe(true);
        expect(container.querySelector('[role="region"]')?.contains(languageLabel!)).toBe(true);

        const select = container.querySelector<HTMLSelectElement>('select');
        expect(select?.value).toBe('de-DE');
        expect([...(select?.options ?? [])].map((option) => option.value)).toEqual(['de-DE', 'de-AT']);

        act(() => root.unmount());
    },
);

// At 390px a field cut "Deutschland" behind its clear button; the header carries a flag-and-code button instead.
test('the mobile header carries the country chooser as a named button without a clear button', () => {
    const { container, root } = renderShell();

    const header = container.querySelector('header')!;
    const trigger = header.querySelector<HTMLButtonElement>('button[aria-label^="Land auswählen"]');
    expect(trigger?.getAttribute('aria-label')).toBe('Land auswählen: Deutschland');
    expect(trigger?.querySelector('img')?.getAttribute('src')).toBe('/vendor/blade-flags/country-de.svg');
    expect(trigger?.textContent).toBe('de');
    expect(header.querySelector('[aria-label="Clear selection"]')).toBeNull();
    expect(header.querySelector('input:not([type="hidden"]):not([aria-hidden="true"])')).toBeNull();
    // The sidebar keeps the full field with its clear button.
    expect(container.querySelector('[role="region"] [aria-label="Clear selection"]')).toBeTruthy();

    act(() => root.unmount());
});

test('picking a language visits its switch URL', () => {
    const { container, root } = renderShell();
    const select = container.querySelector<HTMLSelectElement>('select')!;

    act(() => {
        select.value = 'de-AT';
        select.dispatchEvent(new Event('change', { bubbles: true }));
    });

    expect(visit).toHaveBeenCalledWith('/change_lang_country/de-AT');
    act(() => root.unmount());
});

test('picking a country in the header visits the page under that country', async () => {
    const { container, root } = renderShell();
    const trigger = container.querySelector<HTMLButtonElement>('header button[aria-label^="Land auswählen"]')!;

    await act(async () => trigger.click());
    // The search moved into the popup, named by its placeholder.
    expect(document.querySelector('input[aria-label="Wähle dein Land..."]')).toBeTruthy();
    const austria = [...document.querySelectorAll<HTMLElement>('[role="option"]')].find(
        (option) => option.textContent === 'Österreich',
    );
    expect(austria).toBeDefined();
    await act(async () => austria!.click());

    expect(visit).toHaveBeenCalledWith('/at/meetups');
    act(() => root.unmount());
});

// Not in the old frame, whose sidebar offered guests nothing: the owner asked for a way to log in from the shell.
test('a guest finds "Log in" in the sidebar footer and in the mobile header', () => {
    const { container, root } = renderShell();

    const links = [...container.querySelectorAll<HTMLAnchorElement>('a[href="/login"]')];
    expect(links.find((link) => link.textContent === 'Log in' && !link.closest('header'))).toBeDefined();
    expect(container.querySelector('header a[href="/login"][aria-label="Log in"]')).toBeTruthy();

    act(() => root.unmount());
});

// `/docs/api` is no Inertia page: a router visit rendered its HTML in a blank white modal. The owner wants all three
// "Weitere" links in a new tab.
test('KI-Assistent, API Dokumentation and Repository open as plain links in a new tab', () => {
    const { container, root } = renderShell();

    for (const href of [
        '/ki-assistent',
        '/docs/api',
        'https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal-rust',
    ]) {
        const link = container.querySelector<HTMLAnchorElement>(`a[href="${href}"]`);
        expect(link, href).toBeTruthy();
        expect(link!.target).toBe('_blank');
        expect(link!.rel).toBe('noopener noreferrer');
        expect(link!.hasAttribute('data-router-link')).toBe(false);
    }

    act(() => root.unmount());
});

test('a signed-in member gets the account menu instead of "Log in"', () => {
    const { container, root } = renderShell({ name: 'Satoshi' });

    expect(container.querySelector('a[href="/login"]')).toBeNull();
    expect(container.textContent).toContain('Satoshi');

    act(() => root.unmount());
});

// The old sidebar wrapped `livewire:timezone.chooser` in `@if(auth()->check())`.
test('a guest gets no timezone chooser', () => {
    const { container, root } = renderShell();

    expect(labelled(container, 'Zeitzone')).toBeUndefined();

    act(() => root.unmount());
});

test('a signed-in member picks a timezone in the sidebar and it is saved', async () => {
    member.timezone = 'Europe/Berlin';
    const { container, root } = renderShell({ name: 'Satoshi' });

    const label = labelled(container, 'Zeitzone');
    expect(container.querySelector('[role="region"]')?.contains(label!)).toBe(true);
    const field = label!.parentElement!;
    expect(field.querySelector<HTMLInputElement>('input[placeholder="Wähle deine Zeitzone..."]')?.value).toBe(
        'Europe/Berlin',
    );

    await act(async () => field.querySelector<HTMLButtonElement>('button[aria-label="Open list"]')!.click());
    const vienna = [...document.querySelectorAll<HTMLElement>('[role="option"]')].find(
        (option) => option.textContent === 'Europe/Vienna',
    );
    expect(vienna).toBeDefined();
    await act(async () => vienna!.click());

    expect(put).toHaveBeenCalledWith('/de/settings/timezone', { timezone: 'Europe/Vienna' }, { preserveScroll: true });
    act(() => root.unmount());
});

// @vitest-environment happy-dom
// A `.ts` file with `createElement`: a `.test.tsx` under `pages/` would match the Inertia page glob and ship.
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, test, vi } from 'vitest';

import Login from './Login';

const post = vi.hoisted(() => vi.fn());

vi.mock('@inertiajs/react', async (importOriginal) => ({
    ...(await importOriginal<typeof import('@inertiajs/react')>()),
    router: { post, visit: vi.fn() },
}));
vi.mock('@/lib/shared', () => ({
    useShared: () => ({
        status: null,
        langCountry: 'de-DE',
        translations: { locale: 'de', fallbackLocale: 'en', lines: {}, choices: {} },
    }),
}));
vi.mock('@/lib/mill-auth', () => ({
    connectMill: vi.fn(),
    dropFailedBunker: vi.fn(),
    hasNostrExtension: () => true,
}));
vi.mock('@/lib/login-poll', () => ({ useLoginPoll: () => false }));
vi.mock('@/components/portal/seo-head', () => ({ SeoHead: () => null }));
vi.mock('@/layouts/auth-shell', () => ({ AuthShell: ({ children }: { children: unknown }) => children }));

declare global {
    var IS_REACT_ACT_ENVIRONMENT: boolean;
}
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
    document.body.style.overflow = '';
    delete window.nostr;
});

const props = {
    seo: {} as never,
    nostrChallenge: 'challenge',
    lnurl: 'LNURL1',
    qrCode: 'data:image/svg+xml,',
    lightningStatusUrl: '/login/lightning/status',
    checkErrorUrl: '/api/check-auth-error',
    nostrLoginUrl: '/login/nostr',
    k1: 'k1',
    languages: [],
};

// A successful login is a redirect Inertia follows without a page load: the login page unmounts while it still shows
// its signing overlay. The body kept `overflow: hidden`, and no page after it scrolled until a reload.
test('the scroll lock of a Nostr login ends with the login page', async () => {
    window.nostr = { signEvent: async (event: object) => ({ ...event, id: 'id', pubkey: 'pubkey', sig: 'sig' }) };
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() => root.render(createElement(Login, props)));

    await act(async () => container.querySelector<HTMLButtonElement>('button[aria-busy]')?.click());

    expect(post).toHaveBeenCalledWith('/login/nostr', expect.anything(), expect.anything());
    expect(document.body.style.overflow).toBe('hidden');

    act(() => root.unmount());
    container.remove();
    expect(document.body.style.overflow).toBe('');
});

// The server refuses a login event that does not name the portal (NIP-42 `relay`), so a relay AUTH a client signed for
// another relay logs in nobody.
test('the Nostr login event names this portal as its relay', async () => {
    const signEvent = vi.fn(async (event: object) => ({ ...event, id: 'id', pubkey: 'pubkey', sig: 'sig' }));
    window.nostr = { signEvent };
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() => root.render(createElement(Login, props)));

    await act(async () => container.querySelector<HTMLButtonElement>('button[aria-busy]')?.click());

    expect(signEvent).toHaveBeenCalledWith(
        expect.objectContaining({
            kind: 22242,
            tags: [
                ['relay', window.location.origin],
                ['challenge', 'challenge'],
            ],
        }),
    );

    act(() => root.unmount());
    container.remove();
});

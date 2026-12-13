// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, test, vi } from 'vitest';

import { ErrorShell } from './error-shell';

vi.mock('@/lib/shared', () => ({
    useShared: () => ({
        translations: {
            locale: 'de',
            fallbackLocale: 'en',
            lines: { 'Page Expired': 'Seite abgelaufen', Forbidden: 'Verboten' },
            choices: {},
        },
    }),
}));

declare global {
    var IS_REACT_ACT_ENVIRONMENT: boolean;
}
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
    document.body.innerHTML = '';
});

function render(status: number, message: string): string {
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() => root.render(<ErrorShell status={status} message={message} />));
    const heading = container.querySelector('h1')?.textContent ?? '';
    act(() => root.unmount());

    return heading;
}

// laravel-rust 0.3.0 refuses a failed CSRF check with `403` and `TokenMismatch` instead of `419`.
test('a refused CSRF check reads as an expired page, not as a denial', () => {
    expect(render(403, 'CSRF token mismatch.')).toBe('Seite abgelaufen');
});

test('any other 403 stays a denial', () => {
    expect(render(403, '')).toBe('Verboten');
});

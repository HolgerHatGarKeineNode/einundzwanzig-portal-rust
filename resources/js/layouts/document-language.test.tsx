// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, test } from 'vitest';

import { DocumentLanguage } from './document-language';

declare global {
    var IS_REACT_ACT_ENVIRONMENT: boolean;
}
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
    document.documentElement.lang = '';
});

// A language switch redirects back to the same URL, which Inertia applies as a history replace: the layout gets new
// props, but no `navigate` event fires. Nothing here touches the router, so only the props can move `<html lang>`.
test('a props update with a new locale sets the document language', () => {
    const root = createRoot(document.createElement('div'));
    const navigations: Event[] = [];
    document.addEventListener('inertia:navigate', (event) => navigations.push(event));

    act(() => root.render(<DocumentLanguage locale="de">page</DocumentLanguage>));
    expect(document.documentElement.lang).toBe('de');

    act(() => root.render(<DocumentLanguage locale="en_GB">page</DocumentLanguage>));
    expect(document.documentElement.lang).toBe('en-GB');
    expect(navigations).toEqual([]);

    act(() => root.unmount());
});

test('a page without a locale leaves the document language alone', () => {
    document.documentElement.lang = 'de';
    const root = createRoot(document.createElement('div'));

    act(() => root.render(<DocumentLanguage>page</DocumentLanguage>));
    expect(document.documentElement.lang).toBe('de');

    act(() => root.unmount());
});

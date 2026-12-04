import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { expect, test } from 'vitest';

import { appOptions } from './app-options';
import { DocumentLanguage } from './layouts/document-language';

test('every page is wrapped in the layout that keeps the document language', () => {
    expect(appOptions.layout?.()).toBe(DocumentLanguage);
});

test('the app boots with an object literal the Inertia plugin can add the page resolver to', () => {
    // `@inertiajs/vite` injects `resolve` only into an object literal; given the bare variable no
    // page resolves, in the browser or the server render ("resolve is not a function").
    const entry = readFileSync(fileURLToPath(new URL('./app.tsx', import.meta.url)), 'utf8');
    expect(entry).toMatch(/createInertiaApp\(\{\s*\.\.\.appOptions\s*\}\)/);
});

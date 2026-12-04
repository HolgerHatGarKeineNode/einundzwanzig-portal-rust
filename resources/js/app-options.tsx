import { FluxProvider } from '@fluxui-dev/react/inertia';
import type { createInertiaApp } from '@inertiajs/react';

import { DocumentLanguage } from '@/layouts/document-language';

/** The options `app.tsx` boots the client and the server render with; a module of its own so a test can read them. */
export const appOptions = {
    serverHead: true,
    progress: {
        color: '#F7931A',
    },
    layout: () => DocumentLanguage,
    withApp: (app) => <FluxProvider>{app}</FluxProvider>,
} satisfies Parameters<typeof createInertiaApp>[0];

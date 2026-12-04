import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { appOptions } from '@/app-options';

// An object literal, not the bare variable: `@inertiajs/vite` injects the page resolver into the literal only.
void createInertiaApp({ ...appOptions });

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}

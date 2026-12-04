import type { Mill, MillConnection, MillOpenOptions } from '@/vendor/nostr-mill/mill.umd.js';

/**
 * The PHP app's `millAuth.js`, a wrapper of nostr-mill 1.7.0 (`vendor/nostr-mill`, copied from the PHP app). Mill
 * loads on demand, so `window.nostr` stays untouched until a successful connect; otherwise a NIP-07 extension would
 * be invisible. A failed NIP-46 state is dropped so it cannot hide Google and Lightning.
 */

declare global {
    interface Window {
        MILL?: Mill;
        /** Set once mill installed its signer as `window.nostr`, which then is not an extension. */
        __millWindowNostr?: boolean;
    }
}

const BUNKER_STORAGE_KEY = 'mill:nip46:state';
const CONNECT_TIMEOUT_MS = 90_000;

/** The PHP app's dark chrome, with the design system's accent (`#f7931a`) and Inconsolata. */
const MILL_CHROME = {
    appName: 'EINUNDZWANZIG',
    theme: {
        '--mill-bg': '#09090b',
        '--mill-surface': '#18181b',
        '--mill-card': '#27272a',
        '--mill-card-hover': '#3f3f46',
        '--mill-inset': 'rgba(0,0,0,0.25)',
        '--mill-inset-strong': 'rgba(0,0,0,0.4)',
        '--mill-overlay': 'rgba(9,9,11,0.72)',
        '--mill-border': '#3f3f46',
        '--mill-border-light': '#52525b',
        '--mill-accent': '#f7931a',
        '--mill-accent-hover': '#f9a03c',
        '--mill-accent-dim': 'rgba(247,147,26,0.13)',
        '--mill-teal': '#a1a1aa',
        '--mill-teal-dim': 'rgba(161,161,170,0.13)',
        '--mill-text': '#fafafa',
        '--mill-text-secondary': '#a1a1aa',
        '--mill-muted': '#71717a',
        '--mill-danger': '#f87171',
        '--mill-danger-dim': 'rgba(248,113,113,0.13)',
        '--mill-warning': '#fbbf24',
        '--mill-warning-dim': 'rgba(251,191,36,0.13)',
        '--mill-success': '#4ade80',
        '--mill-success-dim': 'rgba(74,222,128,0.13)',
        '--mill-radius': '8px',
        '--mill-border-width': '1px',
        '--mill-border-style': 'solid',
        '--mill-shadow': '0 25px 50px -12px rgba(0,0,0,0.7)',
        '--mill-font': '"Inconsolata", ui-monospace, monospace',
        '--mill-font-mono': '"Inconsolata", ui-monospace, monospace',
    },
    header: { title: 'EINUNDZWANZIG', message: '', align: 'center', label: '' },
    tip: false,
    footer: { attribution: false },
};

let millModule: Promise<Mill> | null = null;

function loadMill(): Promise<Mill> {
    millModule ??= import('@/vendor/nostr-mill/mill.umd.js').then((module) => {
        // Loaded as a script, the UMD bundle sets `window.MILL`; a bundler may hand it over as the module instead.
        const mill = window.MILL ?? module.default;
        if (!mill) throw new Error('MILL failed to load');
        return mill;
    });

    return millModule;
}

/** A NIP-07 browser extension, not a signer mill installed. */
export function hasNostrExtension(): boolean {
    if (window.__millWindowNostr) return false;

    return typeof window.nostr?.signEvent === 'function';
}

export function dropFailedBunker(): void {
    try {
        sessionStorage.removeItem(BUNKER_STORAGE_KEY);
    } catch {
        // private mode / disabled storage
    }

    if (window.__millWindowNostr) {
        delete window.nostr;
        window.__millWindowNostr = false;
    }
}

/**
 * Opens mill for the given methods and resolves once it connected, with its signer installed as `window.nostr`.
 * Rejects with `cancelled` when the dialog closes and with `timeout` after 90 seconds.
 */
export async function connectMill(methods: string[], pomegranate = false): Promise<MillConnection | undefined> {
    if (methods.includes('nip46')) dropFailedBunker();

    const mill = await loadMill();

    return new Promise((resolve, reject) => {
        let settled = false;

        const finish = (settle: () => void) => {
            if (settled) return false;
            settled = true;
            window.clearTimeout(timer);
            settle();
            return true;
        };

        const timer = window.setTimeout(() => {
            if (settled) return;
            settled = true;
            mill.close?.();
            dropFailedBunker();
            reject(new Error('timeout'));
        }, CONNECT_TIMEOUT_MS);

        const options: MillOpenOptions = {
            ...MILL_CHROME,
            methods,
            onConnected: (connection) => {
                if (!finish(() => resolve(connection))) return;
                if (connection?.signer && mill.installAsWindowNostr) {
                    mill.installAsWindowNostr(connection.signer);
                    window.__millWindowNostr = true;
                }
            },
            onClose: () => {
                finish(() => reject(new Error('cancelled')));
            },
        };
        if (pomegranate) options.pomegranate = true;

        const element = mill.open(options);
        // mill 1.7.0's open() always starts with `_state.method = null` and has no start screen: skip the one-card picker.
        if (methods.length === 1 && element?._state) {
            element._state.method = methods[0];
            element._render?.();
        }
    });
}

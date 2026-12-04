import type { Mill, MillConnection, MillOpenOptions } from '@/vendor/nostr-mill/mill.umd.js';

import { MILL_CHROME } from './mill-chrome';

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

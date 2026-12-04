/** The part of nostr-mill 1.7.0's API that `lib/mill-auth.ts` uses. */
export type MillSigner = { signEvent: (event: object) => Promise<unknown> };

export type MillConnection = { signer?: MillSigner };

export type MillOpenOptions = Record<string, unknown> & {
    methods: string[];
    pomegranate?: boolean;
    onConnected: (connection: MillConnection | undefined) => void;
    onClose: () => void;
};

/** The `<nostr-signer>` element `open()` mounts; `_state` and `_render` are internals mill 1.7.0 exposes. */
export type MillElement = HTMLElement & { _state?: { method: string | null }; _render?: () => void };

export type Mill = {
    open: (options: MillOpenOptions) => MillElement | undefined;
    close?: () => void;
    installAsWindowNostr?: (signer: MillSigner) => void;
};

declare const MILL: Mill | undefined;
export default MILL;

import { toast } from '@fluxui-dev/react';

/** The old `x-copy-to-clipboard`: copy, then confirm with the same toast and wording. */
export function copyToClipboard(text: string): void {
    navigator.clipboard.writeText(text).then(
        () => toast({ heading: 'Erfolg!', text: 'In die Zwischenablage kopiert', variant: 'success', duration: 3000 }),
        () => toast({ heading: 'Kopieren nicht möglich', text, variant: 'danger' }),
    );
}

import { toast } from '@fluxui-dev/react';

import type { Translate } from '@/lib/translation';

/** The old `x-copy-to-clipboard`: copy, then confirm with the same toast and wording. */
export function copyToClipboard(text: string, t: Translate): void {
    navigator.clipboard.writeText(text).then(
        () => toast({ heading: t('Success!'), text: t('Copied into clipboard'), variant: 'success', duration: 3000 }),
        () => toast({ heading: t('Copying failed'), text, variant: 'danger' }),
    );
}

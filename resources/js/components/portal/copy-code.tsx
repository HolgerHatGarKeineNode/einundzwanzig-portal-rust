import { copyToClipboard } from '@/lib/clipboard';
import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';

/**
 * A long key (npub, naddr) that copies itself on click, Enter or Space, as the old `<code x-copy-to-clipboard>` did.
 * It is a real button now, so it needs no hand-written key handling.
 */
export function CopyCode({
    value,
    className,
    ...props
}: {
    value: string;
    className?: string;
    'data-testid'?: string;
}) {
    const { t } = useTranslator();
    return (
        <button
            type="button"
            title={t('In die Zwischenablage kopieren')}
            onClick={() => copyToClipboard(value, t)}
            className={cx(
                'block w-full min-w-0 cursor-pointer rounded-md border border-line bg-surface-sunken p-2 text-start font-mono text-sm wrap-anywhere text-ink transition-colors duration-(--duration-quick) hover:border-line-strong',
                className,
            )}
            {...props}
        >
            <code>{value}</code>
        </button>
    );
}

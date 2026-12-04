import { Button } from '@fluxui-dev/react';
import { ClipboardIcon, GlobeAltIcon, LinkIcon, LockClosedIcon, ServerIcon } from '@fluxui-dev/react/icons';

import { copyToClipboard } from '@/lib/clipboard';
import { useTranslator } from '@/lib/translation';
import type { ServiceAccess as Access } from '@/types/pages/services';

/** The ways into a service, each with its copy button: Clearnet, Onion, I2P, pkdns, then the IP. */
export function ServiceAccess({ service, compact = false }: { service: Access; compact?: boolean }) {
    const { t } = useTranslator();
    const urls = [
        { href: service.url_clearnet, label: 'Clearnet', icon: GlobeAltIcon },
        { href: service.url_onion, label: compact ? 'Onion' : 'Onion / Tor', icon: LockClosedIcon },
        { href: service.url_i2p, label: 'I2P', icon: LinkIcon },
        { href: service.url_pkdns, label: 'pkdns', icon: LinkIcon },
    ].filter((url): url is typeof url & { href: string } => Boolean(url.href));

    if (urls.length === 0 && !service.ip) return null;

    return (
        <ul className="flex flex-col gap-1">
            {urls.map(({ href, label, icon: Icon }) => (
                <li key={label} className="flex items-center justify-between gap-2">
                    <a
                        href={href}
                        target="_blank"
                        rel="noopener noreferrer"
                        title={href}
                        className="inline-flex min-h-10 min-w-0 items-center gap-2 rounded-sm font-medium text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                    >
                        <Icon variant="mini" className="size-5 shrink-0 text-ink-muted" aria-hidden />
                        <span>{label}</span>
                    </a>
                    <Button
                        size="sm"
                        variant="ghost"
                        icon={ClipboardIcon}
                        aria-label={t('Copy :label address', { label })}
                        onClick={() => copyToClipboard(href, t)}
                    >
                        {t('Copy')}
                    </Button>
                </li>
            ))}
            {service.ip ? (
                <li className="flex items-center justify-between gap-2">
                    <span className="inline-flex min-h-10 min-w-0 items-center gap-2 font-mono text-sm wrap-anywhere text-ink">
                        <ServerIcon variant="mini" className="size-5 shrink-0 text-ink-muted" aria-hidden />
                        {service.ip}
                    </span>
                    <Button
                        size="sm"
                        variant="ghost"
                        icon={ClipboardIcon}
                        aria-label={t('Copy IP address')}
                        onClick={() => copyToClipboard(service.ip ?? '', t)}
                    >
                        {t('Copy')}
                    </Button>
                </li>
            ) : null}
        </ul>
    );
}

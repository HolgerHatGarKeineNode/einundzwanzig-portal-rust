import { Tooltip } from '@fluxui-dev/react';
import { GlobeAltIcon } from '@fluxui-dev/react/icons';
import type { ComponentType, SVGProps } from 'react';

import { MatrixIcon, SignalIcon, SimplexIcon, TelegramIcon, XBrandIcon } from '@/components/portal/brand-icons';
import { type Translate, useTranslator } from '@/lib/translation';
import type { MeetupLinks } from '@/types/pages/shared';

type Icon = ComponentType<SVGProps<SVGSVGElement> & { variant?: 'outline' | 'solid' | 'mini' | 'micro' }>;
/** `icon: null` shows the channel's name ("Nostr") as a word: Nostr has no common mark, and the bolt means Lightning. */
export type Channel = { href: string; title: string; icon: Icon | null };

/** The seven contact channels in the old order and with the old titles; each shows its brand mark. */
export function meetupChannels(links: MeetupLinks, t: Translate): Channel[] {
    const channels: { value: string | null; href: string; title: string; icon: Icon | null }[] = [
        { value: links.telegram_link, href: links.telegram_link ?? '', title: t('Telegram'), icon: TelegramIcon },
        { value: links.webpage, href: links.webpage ?? '', title: t('Website'), icon: GlobeAltIcon },
        {
            value: links.twitter_username,
            href: `https://twitter.com/${links.twitter_username}`,
            title: t('Twitter'),
            icon: XBrandIcon,
        },
        { value: links.matrix_group, href: links.matrix_group ?? '', title: t('Matrix'), icon: MatrixIcon },
        { value: links.nostr, href: `https://njump.me/${links.nostr}`, title: t('Nostr'), icon: null },
        {
            value: links.simplex,
            href: links.simplex ?? '',
            title: t('Simplex'),
            icon: SimplexIcon,
        },
        { value: links.signal, href: links.signal ?? '', title: t('Signal'), icon: SignalIcon },
    ];
    return channels.filter((channel) => channel.value);
}

/** A lecturer's website, Twitter and Nostr, in the old order. */
export function personChannels(
    links: { website: string | null; twitter_username: string | null; nostr: string | null },
    t: Translate,
): Channel[] {
    const channels: (Channel | null)[] = [
        links.website ? { href: links.website, title: t('Website'), icon: GlobeAltIcon } : null,
        links.twitter_username
            ? { href: `https://twitter.com/${links.twitter_username}`, title: t('Twitter'), icon: XBrandIcon }
            : null,
        links.nostr ? { href: `https://njump.me/${links.nostr}`, title: t('Nostr'), icon: null } : null,
    ];
    return channels.filter((channel): channel is Channel => channel !== null);
}

/**
 * Icon links to a record's channels. Each is a 44px square with its channel as the accessible name and a tooltip with
 * the channel's name on hover and focus; the old 20px icon-only links named themselves through `title` alone.
 */
export function SocialLinks({ links, meetupName }: { links: MeetupLinks; meetupName: string }) {
    const { t } = useTranslator();
    return <ChannelLinks channels={meetupChannels(links, t)} owner={meetupName} />;
}

export function ChannelLinks({ channels, owner }: { channels: Channel[]; owner: string }) {
    const { t } = useTranslator();
    if (channels.length === 0) return null;

    return (
        <ul className="flex flex-wrap gap-1" aria-label={t('Channels of :name', { name: owner })}>
            {channels.map(({ href, title, icon: Icon }) => (
                <li key={title}>
                    <Tooltip content={title}>
                        <a
                            href={href}
                            target="_blank"
                            rel="noopener noreferrer"
                            aria-label={t(':title (opens in a new tab)', { title })}
                            className="flex h-11 min-w-11 items-center justify-center rounded-md text-ink-muted transition-colors duration-(--duration-quick) hover:bg-surface-sunken hover:text-accent-content"
                        >
                            {Icon ? (
                                <Icon aria-hidden className="size-5" />
                            ) : (
                                <span aria-hidden className="px-1 text-sm font-semibold">
                                    {title}
                                </span>
                            )}
                        </a>
                    </Tooltip>
                </li>
            ))}
        </ul>
    );
}

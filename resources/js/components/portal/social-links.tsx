import {
    BoltIcon,
    ChatBubbleBottomCenterTextIcon,
    ChatBubbleLeftIcon,
    GlobeAltIcon,
    PaperAirplaneIcon,
    ShieldCheckIcon,
    XMarkIcon,
} from '@fluxui-dev/react/icons';
import type { ComponentType, SVGProps } from 'react';

import { type Translate, useTranslator } from '@/lib/translation';
import type { MeetupLinks } from '@/types/pages/shared';

type Icon = ComponentType<SVGProps<SVGSVGElement> & { variant?: 'outline' | 'solid' | 'mini' | 'micro' }>;
export type Channel = { href: string; title: string; icon: Icon };

/** The seven contact channels in the old order, with the old titles and icons. */
export function meetupChannels(links: MeetupLinks, t: Translate): Channel[] {
    const channels: { value: string | null; href: string; title: string; icon: Icon }[] = [
        { value: links.telegram_link, href: links.telegram_link ?? '', title: t('Telegram'), icon: PaperAirplaneIcon },
        { value: links.webpage, href: links.webpage ?? '', title: t('Website'), icon: GlobeAltIcon },
        {
            value: links.twitter_username,
            href: `https://twitter.com/${links.twitter_username}`,
            title: t('Twitter'),
            icon: XMarkIcon,
        },
        { value: links.matrix_group, href: links.matrix_group ?? '', title: t('Matrix'), icon: ChatBubbleLeftIcon },
        { value: links.nostr, href: `https://njump.me/${links.nostr}`, title: t('Nostr'), icon: BoltIcon },
        {
            value: links.simplex,
            href: links.simplex ?? '',
            title: t('Simplex'),
            icon: ChatBubbleBottomCenterTextIcon,
        },
        { value: links.signal, href: links.signal ?? '', title: t('Signal'), icon: ShieldCheckIcon },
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
            ? { href: `https://twitter.com/${links.twitter_username}`, title: t('Twitter'), icon: XMarkIcon }
            : null,
        links.nostr ? { href: `https://njump.me/${links.nostr}`, title: t('Nostr'), icon: BoltIcon } : null,
    ];
    return channels.filter((channel): channel is Channel => channel !== null);
}

/**
 * Icon links to a record's channels. Each is a 40px square with its channel as the accessible name; the old 20px
 * icon-only links named themselves through `title` alone.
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
                    <a
                        href={href}
                        target="_blank"
                        rel="noopener noreferrer"
                        title={title}
                        aria-label={t(':title (opens in a new tab)', { title })}
                        className="flex size-11 items-center justify-center rounded-md text-ink-muted transition-colors sm:size-10 duration-(--duration-quick) hover:bg-surface-sunken hover:text-accent-content"
                    >
                        <Icon variant="mini" className="size-5" />
                    </a>
                </li>
            ))}
        </ul>
    );
}

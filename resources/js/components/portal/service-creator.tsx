import { Avatar } from '@fluxui-dev/react';
import { MagnifyingGlassIcon } from '@fluxui-dev/react/icons';

import { shortName } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import { ownPhoto } from '@/lib/avatar';
import type { ServiceCreator as Creator } from '@/types/pages/services';

/** Who listed a service, or "Anonym"; with the njump link that lets a visitor check the npub. */
export function ServiceCreator({ creator, short = false }: { creator: Creator; short?: boolean }) {
    const { t } = useTranslator();
    if (creator === null) return <span className="text-ink-muted italic">{t('Anonym')}</span>;

    return (
        <div className="flex flex-col items-start gap-1">
            <span className="flex items-center gap-2">
                <Avatar size="xs" circle name={creator.name} src={ownPhoto(creator.profile_photo_url)} alt="" />
                <span className="font-medium" title={creator.name}>
                    {short ? shortName(creator.name) : creator.name}
                </span>
            </span>
            {creator.nostr ? (
                <a
                    href={`https://njump.me/${creator.nostr}`}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex min-h-10 items-center gap-1 rounded-sm text-sm text-ink-muted underline underline-offset-4 hover:text-ink"
                >
                    <MagnifyingGlassIcon variant="micro" className="size-4" aria-hidden />
                    {t('Ersteller auf Nostr validieren (njump)')}
                </a>
            ) : null}
        </div>
    );
}

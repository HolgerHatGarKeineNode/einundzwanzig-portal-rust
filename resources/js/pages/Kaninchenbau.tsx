import { ArrowTopRightOnSquareIcon } from '@fluxui-dev/react/icons';

import { Plate, PlateHeader } from '@/components/plate';
import { PublicPage } from '@/layouts/public-page';
import { useTranslator } from '@/lib/translation';
import type { KaninchenbauProps } from '@/types/pages/misc';

const embedUrl = 'https://www.easyzoom.com/embed/1322a81aa55e4fd6a3188f6217476652';

/**
 * `/kaninchenbau`, the old `helper/follow-the-rabbit.blade.php`: the easyzoom rabbit-hole infographic, embedded.
 * The old page was the bare iframe; it gains a title band (the SEO title, so a screen reader lands on a heading) and
 * the iframe a `title`, which an embedded document needs to be announced at all.
 *
 * The iframe is transparent and sits on a plum-ember field with a message card. While easyzoom loads, or if a browser
 * or filter blocks the embed, that field shows instead of a bare white box. No JS: an iframe can finish loading before
 * hydration, so an `onLoad` switch would miss it. The source link below works either way.
 */
export default function Kaninchenbau({ seo }: KaninchenbauProps) {
    const { t } = useTranslator();
    return (
        <PublicPage seo={seo} width="wide">
            <PlateHeader
                domain="editorial"
                title={t('Bitcoin - Rabbit Hole')}
                description={t('The interactive infographic of the Bitcoin rabbit hole: zoom, pan, explore.')}
            />
            <div className="flex flex-col gap-3">
                <div className="relative isolate h-[80vh] min-h-96 overflow-hidden rounded-plate border border-line bg-surface-sunken">
                    <Plate domain="editorial" across className="absolute inset-0 -z-10 opacity-90" />
                    <div className="absolute inset-0 -z-10 grid place-items-center p-6">
                        <div className="flex max-w-md flex-col gap-2 rounded-plate bg-surface-raised p-6 text-ink shadow-plate">
                            <p className="font-semibold">{t('The infographic is loading')}</p>
                            <p className="text-ink-muted">
                                {t(
                                    'If this area stays empty, your browser blocks the embed. Then open the map directly at easyzoom.',
                                )}
                            </p>
                        </div>
                    </div>
                    <iframe
                        src={embedUrl}
                        title={t('Bitcoin - Rabbit Hole (interactive infographic)')}
                        allowFullScreen
                        className="size-full bg-transparent"
                    />
                </div>
                <a
                    href={embedUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex min-h-11 items-center gap-2 self-start rounded-md text-sm text-ink underline underline-offset-4 hover:decoration-accent-content"
                >
                    <ArrowTopRightOnSquareIcon aria-hidden className="size-4" />
                    {t('Open the infographic at easyzoom')}
                </a>
            </div>
        </PublicPage>
    );
}

import { ArrowTopRightOnSquareIcon } from '@fluxui-dev/react/icons';

import { Plate, PlateHeader } from '@/components/plate';
import { PublicPage } from '@/layouts/public-page';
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
    return (
        <PublicPage seo={seo} width="wide">
            <PlateHeader
                domain="editorial"
                title="Bitcoin - Rabbit Hole"
                description="Die interaktive Infografik zum Bitcoin-Kaninchenbau: zoomen, verschieben, erkunden."
            />
            <div className="flex flex-col gap-3">
                <div className="relative isolate h-[80vh] min-h-96 overflow-hidden rounded-plate border border-line bg-surface-sunken">
                    <Plate domain="editorial" across className="absolute inset-0 -z-10 opacity-90" />
                    <div className="absolute inset-0 -z-10 grid place-items-center p-6">
                        <div className="flex max-w-md flex-col gap-2 rounded-plate bg-surface-raised p-6 text-ink shadow-plate">
                            <p className="font-semibold">Die Infografik wird geladen</p>
                            <p className="text-ink-muted">
                                Bleibt es bei dieser Fläche, blockiert dein Browser die Einbettung. Dann öffne die Karte
                                direkt bei easyzoom.
                            </p>
                        </div>
                    </div>
                    <iframe
                        src={embedUrl}
                        title="Bitcoin - Rabbit Hole (interaktive Infografik)"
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
                    Infografik bei easyzoom öffnen
                </a>
            </div>
        </PublicPage>
    );
}

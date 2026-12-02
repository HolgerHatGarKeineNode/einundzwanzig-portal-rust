import { PlateHeader } from '@/components/plate';
import { PublicPage } from '@/layouts/public-page';
import type { KaninchenbauProps } from '@/types/pages/misc';

/**
 * `/kaninchenbau`, the old `helper/follow-the-rabbit.blade.php`: the easyzoom rabbit-hole infographic, embedded.
 * The old page was the bare iframe; it gains a title band (the SEO title, so a screen reader lands on a heading) and
 * the iframe a `title`, which an embedded document needs to be announced at all.
 */
export default function Kaninchenbau({ seo }: KaninchenbauProps) {
    return (
        <PublicPage seo={seo} width="wide">
            <PlateHeader domain="editorial" title="Bitcoin - Rabbit Hole" />
            <iframe
                src="https://www.easyzoom.com/embed/1322a81aa55e4fd6a3188f6217476652"
                title="Bitcoin - Rabbit Hole (interaktive Infografik)"
                allowFullScreen
                className="h-[80vh] w-full rounded-plate border border-line bg-surface-raised"
            />
        </PublicPage>
    );
}

import { type Domain, domainIcons } from '@/design/domains';
import { ownPhoto } from '@/lib/avatar';
import { cx } from '@/lib/cx';

type Props = {
    src: string | null;
    /** Picks the placeholder icon: a meetup without a logo shows the meetup symbol, a lecturer the person. */
    domain: Domain;
    /** Inactive records stay legible: greyscale, never faded (issue #123). */
    muted?: boolean;
    className?: string;
};

/**
 * A logo with transparency needs a white ground, but painted before the image arrives that ground would hide the icon
 * as a white box. So it is set once the image has decoded: on load, or at mount when it came from the cache before
 * hydration (React may miss that load event).
 */
function markLoaded(img: HTMLImageElement | null) {
    if (img?.complete && img.naturalWidth > 0) img.dataset.loaded = '';
}

/**
 * A logo or portrait. Without an image, the domain's icon stands on the calm sunken surface; the icon also sits
 * under a real image, so a slow or broken one shows the symbol, never a white box or a broken glyph. The icon scales
 * with the tile (40 % of its width, 20px at least: the 1.5px outline glyph inks about two thirds of its box). Decorative, as the name always follows.
 */
export function EntityAvatar({ src: given, domain, muted = false, className }: Props) {
    const src = ownPhoto(given);
    const Icon = domainIcons[domain];

    return (
        <div
            aria-hidden
            className={cx(
                'relative flex @container shrink-0 items-center justify-center overflow-hidden rounded-xl bg-surface-sunken',
                muted && 'grayscale',
                className,
            )}
        >
            <Icon className="size-[max(1.25rem,40cqi)] text-ink-muted" />
            {src ? (
                <img
                    src={src}
                    alt=""
                    loading="lazy"
                    ref={markLoaded}
                    onLoad={(event) => markLoaded(event.currentTarget)}
                    onError={(event) => event.currentTarget.remove()}
                    className="absolute inset-0 size-full object-cover data-loaded:bg-white"
                />
            ) : null}
        </div>
    );
}

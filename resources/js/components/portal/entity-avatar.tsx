import { Plate } from '@/components/plate';
import type { Domain } from '@/design/plates';
import { ownPhoto } from '@/lib/avatar';
import { cx } from '@/lib/cx';

type Props = {
    src: string | null;
    domain: Domain;
    /** Inactive records stay legible: greyscale, never faded (issue #123). */
    muted?: boolean;
    className?: string;
};

/**
 * A logo or portrait. Without an image the domain's gradient stands in, carrying the portal mark, instead of the old
 * generic app icon: a meetup without a logo still looks like a meetup. The gradient also sits under a real image, so
 * a slow or broken one shows the domain's colour, never a white box. The mark scales with the tile (20 % of its
 * width, 14px at least), so a 96px portrait slot does not hold a 14px chip. Decorative, as the name always follows.
 */
export function EntityAvatar({ src: given, domain, muted = false, className }: Props) {
    const src = ownPhoto(given);
    const box = cx('shrink-0 overflow-hidden rounded-xl', muted && 'grayscale', className);

    return (
        <Plate domain={domain} className={cx(box, 'relative flex @container items-center justify-center')}>
            <span
                aria-hidden
                className="rounded-[0.3em] bg-surface-raised/90 px-[0.35em] font-display text-[max(0.875rem,20cqi)] leading-normal font-bold text-ink"
            >
                21
            </span>
            {src ? (
                <img
                    src={src}
                    alt=""
                    loading="lazy"
                    onError={(event) => event.currentTarget.remove()}
                    className="absolute inset-0 size-full bg-white object-cover"
                />
            ) : null}
        </Plate>
    );
}

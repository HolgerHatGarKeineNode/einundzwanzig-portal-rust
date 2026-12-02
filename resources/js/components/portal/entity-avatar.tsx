import { Plate } from '@/components/plate';
import type { Domain } from '@/design/plates';
import { cx } from '@/lib/cx';

type Props = {
    src: string | null;
    domain: Domain;
    /** Inactive records stay legible: greyscale, never faded (issue #123). */
    muted?: boolean;
    className?: string;
};

/**
 * A logo or portrait. Without an image the domain's plate stands in, carrying the portal mark, instead of the old
 * generic app icon: a meetup without a logo still looks like a meetup. Decorative, as the name always follows.
 */
export function EntityAvatar({ src, domain, muted = false, className }: Props) {
    const box = cx('shrink-0 overflow-hidden rounded-lg', muted && 'grayscale', className);

    if (src) {
        return <img src={src} alt="" loading="lazy" className={cx(box, 'bg-surface-sunken object-cover')} />;
    }

    return (
        <Plate domain={domain} className={cx(box, 'flex items-center justify-center [--tx-size:8px]')}>
            <span
                aria-hidden
                className="rounded-sm bg-accent px-1 font-display text-sm leading-tight font-bold text-accent-foreground"
            >
                21
            </span>
        </Plate>
    );
}

import type { LocalMoment } from '@/types/pages/shared';

/** `Y-m-d`, as the old `asDate()`. */
export function asDate(moment: LocalMoment): string {
    return moment.iso.slice(0, 10);
}

/** `H:i`, as the old `asTime()`. */
export function asTime(moment: LocalMoment): string {
    return moment.iso.slice(11, 16);
}

/** `Y-m-d H:i (CEST)`, as the old `asDateTime()`. */
export function asDateTime(moment: LocalMoment): string {
    return `${asDate(moment)} ${asTime(moment)} (${moment.zone})`;
}

/**
 * Laravel's `Str::limit($value, $limit)`: untouched up to the limit, otherwise cut, right-trimmed and ended with
 * `...`. Counted in code points, so an umlaut or an emoji is one character as it was with mb_*.
 */
export function limit(value: string, max: number): string {
    const chars = Array.from(value);
    if (chars.length <= max) return value;
    return `${chars.slice(0, max).join('').trimEnd()}...`;
}

/** `trans_choice('one|many', n)` with the German rule: exactly 1 takes the first form, everything else the second. */
export function choice(count: number, one: string, many: string): string {
    return (count === 1 ? one : many).replace(':count', String(count));
}

/** `number_format($n)`: thousands separated by a comma, no decimals. */
export function numberFormat(value: number): string {
    return Math.round(value)
        .toString()
        .replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}

/** The old services list shortened long creator names to `abcd...xyz`. */
export function shortName(name: string): string {
    const chars = Array.from(name);
    return chars.length > 20 ? `${chars.slice(0, 4).join('')}...${chars.slice(-3).join('')}` : name;
}

const relative = new Intl.RelativeTimeFormat('de', { numeric: 'always' });

/**
 * Carbon's `diffForHumans()` in German against the server's `now`, so server and client agree: the largest whole
 * unit, `vor 3 Tagen`. Months and years count 30.4 and 365 days rather than calendar months.
 */
export function fromNow(moment: LocalMoment, now: LocalMoment): string {
    const seconds = Math.round((Date.parse(moment.iso) - Date.parse(now.iso)) / 1000);
    const units: [Intl.RelativeTimeFormatUnit, number][] = [
        ['year', 31_536_000],
        ['month', 2_626_560],
        ['week', 604_800],
        ['day', 86_400],
        ['hour', 3_600],
        ['minute', 60],
    ];
    for (const [unit, size] of units) {
        const amount = Math.trunc(seconds / size);
        if (amount !== 0) return relative.format(amount, unit);
    }

    return relative.format(seconds, 'second');
}

/**
 * Markdown as one line of plain text, for excerpts: images and HTML go, links keep their label, and emphasis, heading
 * and list marks fall away. A course description that opens with `![Flyer](…)` no longer shows that syntax in a list.
 */
export function plainText(markdown: string): string {
    return markdown
        .replace(/!\[[^\]]*\]\([^)]*\)/g, ' ')
        .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
        .replace(/<[^>]+>/g, ' ')
        .replace(/^\s{0,3}(#{1,6}|>|[-*+]|\d+\.)\s+/gm, '')
        .replace(/(\*\*|__|\*|_|`|~~)/g, '')
        .replace(/\s+/g, ' ')
        .trim();
}

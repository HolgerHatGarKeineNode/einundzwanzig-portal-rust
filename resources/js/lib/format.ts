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

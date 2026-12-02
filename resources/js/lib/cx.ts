/** Joins class names and drops the falsy ones. Conflicting Tailwind classes are not merged: don't pass them. */
export function cx(...classes: Array<string | false | null | undefined>): string {
    return classes.filter(Boolean).join(' ');
}

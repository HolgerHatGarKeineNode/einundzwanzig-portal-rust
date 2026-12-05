/*
 * Class strings the gap components share. They copy Flux's own input and menu classes, with two changes made for
 * WCAG: the control border is line-control (1.4.11, see fields.css), and the highlighted option carries the focus
 * ring colour instead of Flux's zinc-50 tint, which is 1.04:1 on white and so no visible focus (2.4.7).
 */

// The input inside has outline-none, so the control draws the global focus ring for it (2.4.7).
export const controlClasses =
    'w-full rounded-lg border border-line-control bg-white text-base text-zinc-700 shadow-xs sm:text-sm ' +
    'has-[input:focus-visible]:outline-2 has-[input:focus-visible]:outline-offset-2 ' +
    'has-[input:focus-visible]:outline-accent-content dark:bg-white/10 dark:text-zinc-300 dark:shadow-none';

export const inputClasses =
    'min-w-0 flex-1 border-0 bg-transparent p-0 text-base text-zinc-700 outline-none placeholder:text-zinc-500 ' +
    'sm:text-sm dark:text-zinc-300 dark:placeholder:text-zinc-400';

export const popupClasses =
    'z-50 max-h-[min(22rem,var(--available-height))] overflow-y-auto rounded-lg border border-zinc-200 bg-white ' +
    'p-[.3125rem] shadow-xs outline-none dark:border-zinc-600 dark:bg-zinc-700';

export const optionClasses =
    'flex cursor-default items-center gap-2 rounded-md px-2 py-1.5 text-sm font-medium text-zinc-800 select-none ' +
    'outline-none data-highlighted:outline-2 data-highlighted:-outline-offset-2 ' +
    'data-highlighted:outline-accent-content dark:text-white';

export const emptyClasses = 'px-2 py-1.5 text-sm text-ink-muted empty:hidden';

export const iconButtonClasses =
    'flex size-6 items-center justify-center rounded-md text-ink-muted hover:bg-zinc-800/5 hover:text-ink ' +
    'dark:hover:bg-white/15';

// A compact closed combobox for toolbars: 44px high (the owner's touch-target floor), Flux's ghost button states.
export const triggerClasses =
    'flex h-11 min-w-11 shrink-0 items-center justify-center gap-1.5 rounded-lg px-2.5 text-sm font-semibold ' +
    'text-ink-muted hover:bg-zinc-800/5 hover:text-ink data-popup-open:bg-zinc-800/5 dark:hover:bg-white/15 ' +
    'dark:data-popup-open:bg-white/15 focus-visible:outline-2 focus-visible:outline-offset-2 ' +
    'focus-visible:outline-accent-content';

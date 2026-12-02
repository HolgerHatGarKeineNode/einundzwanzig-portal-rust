import { Button, Heading } from '@fluxui-dev/react';
import { BookOpenIcon, ClipboardIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';
import { Fragment, type ComponentType, type ReactNode, type SVGProps } from 'react';

import { AppMark } from '@/components/app-mark';
import { Plate } from '@/components/plate';
import { SeoHead } from '@/components/portal/seo-head';
import { copyToClipboard } from '@/lib/clipboard';
import { cx } from '@/lib/cx';
import type { SeoProps } from '@/types/pages/shared';

type Icon = ComponentType<SVGProps<SVGSVGElement> & { variant?: 'outline' | 'solid' | 'mini' | 'micro' }>;

/**
 * The developer docs keep the old standalone frame (no app sidebar): mark, API reference, then the page. The radial
 * orange glow is gone; the docs plate carries the hero, and the text sits on its scrim.
 */
export function DocsLayout({
    seo,
    eyebrow,
    title,
    lead,
    apiReferenceUrl,
    nav,
    children,
}: {
    seo: SeoProps;
    /** Extra links beside "API reference", such as the webhooks page's way to the websockets page. */
    nav?: ReactNode;
    eyebrow: string;
    title: string;
    lead: ReactNode;
    apiReferenceUrl: string;
    children: ReactNode;
}) {
    return (
        <>
            <SeoHead seo={seo} />
            <div className="min-h-dvh bg-surface text-ink">
                <header className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-4 py-6 sm:px-6">
                    <Link href="/welcome" className="flex items-center gap-3 rounded-md">
                        <AppMark className="size-10 text-lg" />
                        <span className="sr-only text-sm font-semibold tracking-tight sm:not-sr-only">
                            EINUNDZWANZIG
                        </span>
                    </Link>
                    <div className="flex items-center gap-2">
                        {nav}
                        <Button href={apiReferenceUrl} variant="ghost" size="sm" icon={BookOpenIcon}>
                            API reference
                        </Button>
                    </div>
                </header>

                <main lang="en">
                    <div className="mx-auto max-w-5xl px-4 sm:px-6">
                        <Plate domain="docs" across className="rounded-plate p-3 pt-16 shadow-plate sm:p-4 sm:pt-28">
                            <div className="plate-scrim flex max-w-3xl flex-col gap-4 p-5 sm:p-8">
                                <p className="font-mono text-sm font-semibold tracking-wide text-accent-content">
                                    {eyebrow}
                                </p>
                                <Heading
                                    level={1}
                                    size="xl"
                                    className="text-4xl font-bold tracking-tight text-balance sm:text-5xl"
                                >
                                    {title}
                                </Heading>
                                <p className="max-w-2xl text-lg text-pretty text-ink-muted">{lead}</p>
                            </div>
                        </Plate>
                    </div>

                    <div className="mx-auto flex max-w-5xl flex-col gap-16 px-4 py-16 sm:px-6">{children}</div>
                </main>
            </div>
        </>
    );
}

/**
 * Backticks in the old strings became `<code>`; this does the same on the client, without HTML. `**bold**` is read
 * too: one old header note used it and printed the asterisks, since the old formatter only knew backticks.
 */
export function Fmt({ children }: { children: string }) {
    return (
        <>
            {children
                .split('`')
                .map((part, index) =>
                    index % 2 === 1 ? (
                        <C key={index}>{part}</C>
                    ) : (
                        <Fragment key={index}>
                            {part
                                .split('**')
                                .map((piece, inner) =>
                                    inner % 2 === 1 ? (
                                        <strong key={inner}>{piece}</strong>
                                    ) : (
                                        <Fragment key={inner}>{piece}</Fragment>
                                    ),
                                )}
                        </Fragment>
                    ),
                )}
        </>
    );
}

/** Inline code. */
export function C({ children }: { children: ReactNode }) {
    return (
        <code className="rounded-sm bg-surface-sunken px-1 py-0.5 font-mono text-[0.9em] wrap-anywhere text-ink">
            {children}
        </code>
    );
}

export function A({ href, children, external = false }: { href: string; children: ReactNode; external?: boolean }) {
    return (
        <a
            href={href}
            className="rounded-sm text-ink underline decoration-accent-content underline-offset-4 hover:decoration-2"
            {...(external ? { target: '_blank', rel: 'noopener noreferrer' } : {})}
        >
            {children}
        </a>
    );
}

export function DocSection({
    title,
    lead,
    children,
    id,
}: {
    title: ReactNode;
    lead?: ReactNode;
    children?: ReactNode;
    id?: string;
}) {
    return (
        <section id={id} className="flex flex-col gap-6">
            <div className="flex flex-col gap-2">
                <Heading level={2} size="xl" className="text-2xl font-bold">
                    {title}
                </Heading>
                {lead ? <P muted>{lead}</P> : null}
            </div>
            {children}
        </section>
    );
}

export function P({
    children,
    muted = false,
    className,
}: {
    children: ReactNode;
    muted?: boolean;
    className?: string;
}) {
    return (
        <p className={cx('max-w-[72ch] leading-relaxed text-pretty', muted ? 'text-ink-muted' : 'text-ink', className)}>
            {children}
        </p>
    );
}

const tones = {
    neutral: 'border-line text-ink-muted',
    accent: 'border-l-accent text-accent-content',
    success: 'border-l-success text-success',
    warn: 'border-l-warn text-warn',
} as const;

/**
 * A note box. The old ones were tinted cards (emerald, orange, amber at 6-8 %), which put grey text on a coloured
 * ground; here the ground stays the raised surface and the tone is a 4px edge plus the icon, so the text keeps ink.
 */
export function Box({
    icon: Icon,
    title,
    tone = 'neutral',
    children,
    className,
    level = 3,
}: {
    icon?: Icon;
    title?: ReactNode;
    /** 2 for the boxes under the page title, before the first section. */
    level?: 2 | 3;
    tone?: keyof typeof tones;
    children: ReactNode;
    className?: string;
}) {
    return (
        <div
            className={cx(
                'flex items-start gap-4 rounded-plate border bg-surface-raised p-5 sm:p-6',
                tone !== 'neutral' && 'border-line border-l-4',
                tones[tone],
                className,
            )}
        >
            {Icon ? <Icon className="mt-0.5 size-5 shrink-0" aria-hidden /> : null}
            <div className="flex min-w-0 flex-col gap-3 text-ink">
                {title ? (
                    <Heading level={level} size="lg" className="text-lg font-semibold">
                        {title}
                    </Heading>
                ) : null}
                {children}
            </div>
        </div>
    );
}

/** A code sample: scrolls on its own (and takes focus, so the keyboard can scroll it), with a copy button. */
export function Code({ children, label, copy = true }: { children: string; label: string; copy?: boolean }) {
    return (
        <div className="relative min-w-0">
            <pre
                tabIndex={0}
                aria-label={label}
                className="overflow-x-auto rounded-plate border border-line bg-surface-raised p-5 pe-14 font-mono text-xs leading-relaxed text-ink"
            >
                <code>{children}</code>
            </pre>
            {copy ? (
                <Button
                    size="sm"
                    variant="ghost"
                    icon={ClipboardIcon}
                    aria-label={`${label} kopieren`}
                    className="absolute end-2 top-2"
                    onClick={() => copyToClipboard(children)}
                />
            ) : null}
        </div>
    );
}

/**
 * A docs table. Below 40rem each row becomes a block and every cell names its column, instead of the old
 * `min-w-[40rem]` that scrolled sideways at 320px.
 */
export function DocTable({
    columns,
    rows,
    rowHeader = false,
}: {
    columns: string[];
    rows: ReactNode[][];
    rowHeader?: boolean;
}) {
    return (
        <div className="doc-table overflow-hidden rounded-plate border border-line bg-surface-raised">
            <table className="w-full text-start text-sm">
                <thead className="bg-surface-sunken text-ink-muted">
                    <tr>
                        {columns.map((column) => (
                            <th key={column} scope="col" className="px-5 py-3 text-start font-semibold">
                                {column}
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody className="divide-y divide-line">
                    {rows.map((cells, row) => (
                        <tr key={row}>
                            {cells.map((cell, index) =>
                                index === 0 && rowHeader ? (
                                    <th
                                        key={index}
                                        scope="row"
                                        data-label={columns[index]}
                                        className="px-5 py-4 text-start align-top font-semibold"
                                    >
                                        {cell}
                                    </th>
                                ) : (
                                    <td key={index} data-label={columns[index]} className="px-5 py-4 align-top">
                                        {cell}
                                    </td>
                                ),
                            )}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

export function Mono({ children, strong = false }: { children: ReactNode; strong?: boolean }) {
    return <span className={cx('font-mono wrap-anywhere', strong && 'font-semibold')}>{children}</span>;
}

export function Note({ children }: { children: ReactNode }) {
    return <span className="mt-1 block text-ink-muted">{children}</span>;
}

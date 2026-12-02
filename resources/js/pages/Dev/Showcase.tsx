import { usePage } from '@inertiajs/react';
import { type ComponentType, lazy, Suspense } from 'react';

import { PlateHeader } from '@/components/plate';
import { Components, Gaps } from '@/dev/showcase/controls';
import { Palette, PlateSheet, TextureMix, TypeSpecimen } from '@/dev/showcase/foundations';
import { AppSample, AuthSample, Shells } from '@/dev/showcase/shells';
import { AppShell } from '@/layouts/app-shell';
import { ErrorShell } from '@/layouts/error-shell';
import { SharedPropsOverride } from '@/lib/shared';
import type { SharedProps } from '@/types/pages/shared';

type Fixture = { shared?: Partial<SharedProps>; props: Record<string, unknown> };

const pageModules = import.meta.glob<{ default: ComponentType<Record<string, unknown>> }>(['../**/*.tsx', '!./**']);
const fixtures = import.meta.glob<Fixture>('../../dev/fixtures/*.json', { import: 'default' });

/**
 * `?page=Meetups/Index` renders that page with `dev/fixtures/Meetups.Index.json`; `&state=empty` picks the
 * `Meetups.Index~empty.json` variant. Page and fixture load lazily, so the proof sheet itself stays small.
 */
function preview(page: string, state: string | null) {
    const loadPage = pageModules[`../${page}.tsx`];
    const loadFixture = fixtures[`../../dev/fixtures/${page.replaceAll('/', '.')}${state ? `~${state}` : ''}.json`];
    if (!loadPage || !loadFixture) return null;

    return lazy(async () => {
        const [{ default: Page }, fixture] = await Promise.all([loadPage(), loadFixture()]);
        const Preview = () => (
            <SharedPropsOverride value={fixture.shared ?? {}}>
                <Page {...fixture.props} />
            </SharedPropsOverride>
        );
        return { default: Preview };
    });
}

const previews = new Map<string, ComponentType | null>();

/**
 * Dev-only proof sheet of the design system ("Andruckbogen"): every plate with its texture, the token palette,
 * type, Flux components in the theme, and the three shells. `?shell=app|auth|error` renders a shell on its own,
 * `?page=<Component>` a page with its fixture.
 */
export default function Showcase() {
    const { url } = usePage();
    const params = new URLSearchParams(url.split('?')[1] ?? '');
    const shell = params.get('shell');
    const page = params.get('page');

    if (page) {
        const key = `${page}~${params.get('state') ?? ''}`;
        if (!previews.has(key)) previews.set(key, preview(page, params.get('state')));
        const Preview = previews.get(key);
        return Preview ? (
            <Suspense fallback={null}>
                <Preview />
            </Suspense>
        ) : (
            <ErrorShell status={404} message={`Keine Fixture für ${page}`} />
        );
    }

    if (shell === 'auth') {
        return <AuthSample />;
    }

    if (shell === 'error') {
        return <ErrorShell status={Number(params.get('status') ?? 404)} message="Not Found" />;
    }

    if (shell === 'app') {
        return <AppSample />;
    }

    return (
        <AppShell user={{ name: 'Satoshi' }}>
            <PlateHeader
                domain="hero"
                title="Andruckbogen"
                description="Das Designsystem des Portals: zwanzig Platten aus Verlauf und Textur, die Farbrollen in beiden Modi, Schrift und die drei Rahmen."
            />
            <PlateSheet />
            <TextureMix />
            <Palette />
            <TypeSpecimen />
            <Components />
            <Gaps />
            <Shells />
        </AppShell>
    );
}

import { usePage } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { Components, Gaps } from '@/dev/showcase/controls';
import { Palette, PlateSheet, TextureMix, TypeSpecimen } from '@/dev/showcase/foundations';
import { AppSample, AuthSample, Shells } from '@/dev/showcase/shells';
import { AppShell } from '@/layouts/app-shell';
import { ErrorShell } from '@/layouts/error-shell';

/**
 * Dev-only proof sheet of the design system ("Andruckbogen"): every plate with its texture, the token palette,
 * type, Flux components in the theme, and the three shells. `?shell=app|auth|error` renders a shell on its own.
 */
export default function Showcase() {
    const { url } = usePage();
    const params = new URLSearchParams(url.split('?')[1] ?? '');
    const shell = params.get('shell');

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

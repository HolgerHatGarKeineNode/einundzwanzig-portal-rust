import { Heading } from '@fluxui-dev/react';
import type { ReactNode } from 'react';

export function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
    return (
        <section aria-labelledby={id} className="flex flex-col gap-4">
            <Heading id={id} level={2} size="lg" className="font-display text-2xl font-bold">
                {title}
            </Heading>
            {children}
        </section>
    );
}

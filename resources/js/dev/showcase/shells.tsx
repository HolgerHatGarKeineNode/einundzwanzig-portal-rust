import { Button, Card, Heading, Text } from '@fluxui-dev/react';
import { Link } from '@inertiajs/react';

import { Plate, PlateHeader } from '@/components/plate';
import { AppShell } from '@/layouts/app-shell';
import { AuthShell } from '@/layouts/auth-shell';

import { Section } from './section';

export function Shells() {
    return (
        <Section id="rahmen" title="Rahmen">
            <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                {(
                    [
                        ['meetups', 'App-Rahmen', '/dev/showcase?shell=app'],
                        ['auth', 'Anmelde-Rahmen', '/dev/showcase?shell=auth'],
                        ['clientError', 'Fehler 404', '/dev/showcase?shell=error&status=404'],
                        ['serverError', 'Fehler 500', '/dev/showcase?shell=error&status=500'],
                    ] as const
                ).map(([domain, label, href]) => (
                    <li key={href}>
                        <Link href={href} className="plate-live group flex flex-col gap-2 rounded-plate">
                            <Plate domain={domain} className="h-24 rounded-plate" />
                            <span className="font-semibold underline-offset-4 group-hover:underline">{label}</span>
                        </Link>
                    </li>
                ))}
            </ul>
        </Section>
    );
}

export function AppSample() {
    const meetups = [
        ['Einundzwanzig Leipzig', 'Do, 11. Dez · 19:00', 'Leipzig'],
        ['Einundzwanzig Kassel', 'Mi, 17. Dez · 19:30', 'Kassel'],
        ['Einundzwanzig Wien', 'Fr, 19. Dez · 18:30', 'Wien'],
    ] as const;

    return (
        <AppShell user={{ name: 'Satoshi' }}>
            <PlateHeader
                domain="meetups"
                title="Meetups"
                description="Bitcoin-Meetups in Deutschland, nach dem nächsten Termin sortiert."
                actions={<Button variant="primary">Meetup anlegen</Button>}
            />
            <ul className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                {meetups.map(([name, date, city]) => (
                    <li key={name}>
                        <Card size="sm" className="plate-live flex flex-col gap-3">
                            <Plate domain="meetupEvents" className="h-16 rounded-lg" />
                            <p className="font-display text-xl font-bold">{date}</p>
                            <div className="flex flex-col">
                                <Text variant="strong" className="font-semibold">
                                    {name}
                                </Text>
                                <Text className="text-ink-muted">{city}</Text>
                            </div>
                        </Card>
                    </li>
                ))}
            </ul>
            <Card size="sm" className="flex flex-col items-start gap-3 sm:flex-row sm:items-center">
                <Plate domain="empty" className="size-16 shrink-0 rounded-lg" />
                <div className="flex flex-col gap-1">
                    <Text variant="strong" className="font-semibold">
                        Keine weiteren Termine
                    </Text>
                    <Text size="lg" className="text-ink-muted">
                        In dieser Region ist gerade nichts geplant.
                    </Text>
                </div>
            </Card>
        </AppShell>
    );
}

export function AuthSample() {
    return (
        <AuthShell>
            <div className="flex flex-col gap-1">
                <Heading level={1} size="xl" className="font-display text-2xl font-bold">
                    Willkommen zurück
                </Heading>
                <Text size="lg" className="text-ink-muted">
                    Signiere mit deinem Nostr-Wallet
                </Text>
            </div>
            <Button variant="primary" className="w-full">
                Log in mit Nostr
            </Button>
            <Button className="w-full">Lightning-Login anzeigen</Button>
        </AuthShell>
    );
}

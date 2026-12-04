import { Button, Heading, Select } from '@fluxui-dev/react';
import {
    ArrowLeftIcon,
    ArrowUpRightIcon,
    BookOpenIcon,
    ChatBubbleLeftRightIcon,
    ClipboardDocumentIcon,
    ClockIcon,
    CodeBracketIcon,
    IdentificationIcon,
    MagnifyingGlassPlusIcon,
    PuzzlePieceIcon,
    RocketLaunchIcon,
    ShieldCheckIcon,
    UserCircleIcon,
    XMarkIcon,
} from '@fluxui-dev/react/icons';
import { Link, router } from '@inertiajs/react';
import { useRef, useState } from 'react';

import { Callout } from '@/components/portal/callout';
import step1 from '@/../images/ki-assistent/step-1.png';
import step2 from '@/../images/ki-assistent/step-2.png';
import step3 from '@/../images/ki-assistent/step-3.png';
import step4 from '@/../images/ki-assistent/step-4.png';
import step5 from '@/../images/ki-assistent/step-5.png';
import step6 from '@/../images/ki-assistent/step-6.png';
import { AppMark } from '@/components/app-mark';
import { bandFrame, ColourPanel, Plate, PlateSwatch } from '@/components/plate';
import { SeoHead } from '@/components/portal/seo-head';
import { copyToClipboard } from '@/lib/clipboard';
import { cx } from '@/lib/cx';
import { useShared } from '@/lib/shared';
import { type Translate, useTranslator } from '@/lib/translation';
import type { KiAssistentProps } from '@/types/pages/misc';

/**
 * `/ki-assistent`: connecting the portal to claude.ai, written for people without technical background. The six
 * steps are the page; everything above them prepares the one thing step 2 needs, the connector address. The old
 * radial glow and the browser-window dots on the screenshots are gone; the assistant plate carries the hero and frames
 * each screenshot instead.
 */
export default function KiAssistent({ seo, mcpUrl, languages, apiReferenceUrl, portalUrl }: KiAssistentProps) {
    const { t } = useTranslator();
    const { langCountry } = useShared();
    const lightbox = useRef<HTMLDialogElement>(null);
    const [zoomed, setZoomed] = useState<Step | null>(null);

    const open = (step: Step) => {
        setZoomed(step);
        lightbox.current?.showModal();
    };

    return (
        <>
            <SeoHead seo={seo} />
            <div className="min-h-dvh bg-surface text-ink">
                <header className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-4 py-6 sm:px-6">
                    <Link href={portalUrl} className="flex items-center gap-3 rounded-md">
                        <AppMark className="size-10 text-lg" />
                        <span className="sr-only text-sm font-semibold sm:not-sr-only">{t('EINUNDZWANZIG')}</span>
                    </Link>
                    <div className="flex items-center gap-2">
                        <Select
                            aria-label={t('Sprache wählen')}
                            size="sm"
                            className="w-40"
                            value={langCountry}
                            onValueChange={(value) => {
                                const url = languages.find((language) => language.value === value)?.url;
                                if (url) router.visit(url);
                            }}
                        >
                            {languages.map((language) => (
                                <Select.Option key={language.value} value={language.value}>
                                    {language.label}
                                </Select.Option>
                            ))}
                        </Select>
                        <Button
                            href={portalUrl}
                            variant="ghost"
                            size="sm"
                            icon={ArrowLeftIcon}
                            className="max-sm:hidden"
                        >
                            {t('Zurück zum Portal')}
                        </Button>
                    </div>
                </header>

                <main>
                    <div className="mx-auto max-w-6xl px-4 sm:px-6">
                        <div className={bandFrame}>
                            <ColourPanel domain="assistant" />
                            <div className="flex max-w-3xl min-w-0 flex-col gap-4 p-6 sm:p-10">
                                <p className="font-mono text-sm font-semibold text-accent-content">
                                    {t('KI-Assistent')}
                                </p>
                                <Heading
                                    level={1}
                                    size="xl"
                                    className="font-display text-4xl font-bold tracking-display text-balance sm:text-5xl"
                                >
                                    {t('EINUNDZWANZIG mit Claude verbinden')}
                                </Heading>
                                <p className="max-w-2xl text-lg text-pretty text-ink-muted">
                                    {t(
                                        'Verwalte deine Meetups, Termine und Kurse ganz einfach per Chat – mit der KI von claude.ai. Ganz ohne Technikwissen.',
                                    )}
                                </p>
                                <div className="flex flex-wrap gap-2 pt-2">
                                    <Button href="#einrichtung" variant="primary" icon={RocketLaunchIcon}>
                                        {t('Einrichtung starten')}
                                    </Button>
                                    <Button href={apiReferenceUrl} target="_blank" variant="ghost" icon={BookOpenIcon}>
                                        {t('Zur API-Dokumentation')}
                                    </Button>
                                </div>
                            </div>
                        </div>
                    </div>

                    <div className="mx-auto flex max-w-6xl flex-col gap-16 px-4 py-16 sm:px-6">
                        <section className="flex flex-col gap-3 rounded-plate border border-line bg-surface-raised p-6 sm:flex-row sm:gap-5 sm:p-8">
                            <PuzzlePieceIcon
                                className="size-7 shrink-0 text-accent-content max-sm:hidden"
                                aria-hidden
                            />
                            <div className="flex flex-col gap-3">
                                <Heading level={2} size="xl" className="text-2xl font-bold">
                                    {t('Was ist der EINUNDZWANZIG-Connector?')}
                                </Heading>
                                <p className="max-w-[68ch] leading-relaxed text-pretty text-ink-muted">
                                    {t(
                                        'Ein Connector verbindet die KI claude.ai mit dem EINUNDZWANZIG-Portal. Du schreibst Claude einfach in normaler Sprache, was du möchtest – zum Beispiel »Füge mein Meetup hinzu« – und Claude erledigt es für dich im Portal. Alles geschieht in deinem Namen und nur mit deiner ausdrücklichen Erlaubnis.',
                                    )}
                                </p>
                            </div>
                        </section>

                        <section className="flex flex-col gap-6" aria-labelledby="requirements">
                            <Heading level={2} size="lg" id="requirements" className="text-xl font-semibold">
                                {t('Das brauchst du')}
                            </Heading>
                            <ul className="grid gap-4 sm:grid-cols-3">
                                {requirements(t).map(({ icon: Icon, text }) => (
                                    <li
                                        key={text}
                                        className="flex items-center gap-4 rounded-plate border border-line bg-surface-raised p-4"
                                    >
                                        <Icon className="size-6 shrink-0 text-accent-content" aria-hidden />
                                        <span className="text-sm font-medium">{text}</span>
                                    </li>
                                ))}
                            </ul>
                        </section>

                        <section
                            aria-labelledby="connector-address"
                            className="flex flex-col gap-4 rounded-plate border border-line bg-surface-raised p-6 sm:p-8"
                        >
                            <div className="flex flex-col gap-1">
                                <Heading
                                    level={2}
                                    size="lg"
                                    id="connector-address"
                                    className="flex items-center gap-2 text-xl font-semibold"
                                >
                                    <PlateSwatch domain="assistant" />
                                    {t('Die Adresse des Connectors')}
                                </Heading>
                                <p className="text-sm text-ink-muted">
                                    {t('Diese Adresse brauchst du in Schritt 2. Du kannst sie hier kopieren:')}
                                </p>
                            </div>
                            <div className="flex flex-col gap-3 sm:flex-row sm:items-center">
                                <code className="min-w-0 flex-1 rounded-lg border border-line-control bg-surface px-4 py-3 font-mono text-sm wrap-anywhere">
                                    {mcpUrl}
                                </code>
                                <Button
                                    variant="primary"
                                    icon={ClipboardDocumentIcon}
                                    className="shrink-0"
                                    onClick={() => copyToClipboard(mcpUrl, t)}
                                >
                                    {t('Adresse kopieren')}
                                </Button>
                            </div>
                        </section>

                        <section id="einrichtung" aria-labelledby="steps" className="flex scroll-mt-8 flex-col gap-12">
                            <Heading level={2} size="xl" id="steps" className="text-2xl font-bold sm:text-3xl">
                                {t('In 6 Schritten eingerichtet')}
                            </Heading>
                            <ol className="flex flex-col gap-16">
                                {steps(t).map((step, index) => (
                                    <li
                                        key={step.number}
                                        className={cx(
                                            'grid items-center gap-6 lg:gap-12',
                                            index % 2 === 1
                                                ? 'lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]'
                                                : 'lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]',
                                        )}
                                    >
                                        <div className={cx('flex flex-col gap-3', index % 2 === 1 && 'lg:order-last')}>
                                            <div className="flex items-center gap-3">
                                                <span
                                                    aria-hidden
                                                    className="flex size-10 shrink-0 items-center justify-center rounded-full bg-accent font-mono text-lg font-bold text-zinc-950"
                                                >
                                                    {step.number}
                                                </span>
                                                <span className="font-mono text-sm font-semibold text-accent-content">
                                                    {t('Schritt :number', { number: step.number })}
                                                </span>
                                            </div>
                                            <Heading level={3} size="lg" className="text-xl font-semibold">
                                                {step.title}
                                            </Heading>
                                            <p className="max-w-[60ch] leading-relaxed text-pretty text-ink-muted">
                                                {step.description}
                                            </p>
                                        </div>
                                        <figure>
                                            <button
                                                type="button"
                                                onClick={() => open(step)}
                                                aria-label={t('Screenshot zu Schritt :number vergrößern', {
                                                    number: step.number,
                                                })}
                                                className="group relative block w-full cursor-zoom-in overflow-hidden rounded-plate border border-line bg-surface-raised shadow-plate transition-[border-color] duration-(--duration-quick) hover:border-line-strong"
                                            >
                                                <Plate domain="assistant" across className="h-1.5" />
                                                {/*
                                                 * The plate fills the slot until the lazy screenshot paints over it
                                                 * (DESIGN.md §7). A failed image is dropped, as EntityAvatar does, so
                                                 * no broken glyph or alt text sits on the plate; the aspect ratio keeps
                                                 * the slot's size either way.
                                                 */}
                                                <div
                                                    className="relative"
                                                    style={{ aspectRatio: `${step.width} / ${step.height}` }}
                                                >
                                                    <Plate domain="assistant" className="absolute inset-0" />
                                                    <img
                                                        src={step.image}
                                                        alt={step.title}
                                                        loading="lazy"
                                                        width={step.width}
                                                        height={step.height}
                                                        className="relative h-auto w-full"
                                                        onError={(event) => event.currentTarget.remove()}
                                                    />
                                                </div>
                                                <span className="absolute end-3 bottom-3 flex size-11 items-center justify-center rounded-full bg-surface-raised text-ink shadow-plate transition-colors duration-(--duration-quick) group-hover:bg-surface-sunken group-focus-visible:bg-surface-sunken">
                                                    <MagnifyingGlassPlusIcon className="size-5" aria-hidden />
                                                </span>
                                            </button>
                                        </figure>
                                    </li>
                                ))}
                            </ol>
                        </section>

                        <section
                            aria-labelledby="examples"
                            className="flex flex-col gap-6 rounded-plate border border-line bg-surface-raised p-6 sm:p-8"
                        >
                            <div className="flex flex-col gap-2">
                                <Heading level={2} size="xl" id="examples" className="text-2xl font-bold">
                                    {t('Das kannst du Claude sagen')}
                                </Heading>
                                <p className="text-sm text-ink-muted">
                                    {t(
                                        'Sprich oder schreibe mit Claude wie mit einem Menschen. Hier ein paar Beispiele:',
                                    )}
                                </p>
                            </div>
                            <ul className="grid gap-3 sm:grid-cols-2">
                                {examples(t).map((example) => (
                                    <li
                                        key={example}
                                        className="flex items-start gap-3 rounded-lg bg-surface-sunken px-4 py-3"
                                    >
                                        <ChatBubbleLeftRightIcon
                                            className="mt-0.5 size-5 shrink-0 text-accent-content"
                                            aria-hidden
                                        />
                                        <q className="text-sm italic">{example}</q>
                                    </li>
                                ))}
                            </ul>
                        </section>

                        <Callout icon={ShieldCheckIcon} variant="secondary">
                            <Callout.Heading>{t('Sicher und in deinem Namen')}</Callout.Heading>
                            <Callout.Text>
                                {t(
                                    'Claude handelt ausschließlich mit deiner Erlaubnis und im Kontext deines eigenen Kontos. Du kannst die Verbindung jederzeit in claude.ai unter »Connectors« wieder trennen.',
                                )}
                            </Callout.Text>
                        </Callout>

                        <section
                            aria-labelledby="developers"
                            className="flex flex-col items-start gap-5 rounded-plate border border-line bg-surface-raised p-6 sm:flex-row sm:items-center sm:justify-between sm:p-8"
                        >
                            <div className="flex items-start gap-4">
                                <CodeBracketIcon className="mt-0.5 size-6 shrink-0 text-ink-muted" aria-hidden />
                                <div className="flex flex-col gap-1">
                                    <Heading level={2} size="lg" id="developers" className="text-lg font-semibold">
                                        {t('Du bist Entwickler?')}
                                    </Heading>
                                    <p className="max-w-md text-sm text-ink-muted">
                                        {t(
                                            'Du möchtest die Daten direkt über die Schnittstelle nutzen? In der API-Dokumentation findest du alle Endpunkte – inklusive Authentifizierung per persönlichem Token.',
                                        )}
                                    </p>
                                </div>
                            </div>
                            <Button
                                href={apiReferenceUrl}
                                target="_blank"
                                variant="primary"
                                icon={ArrowUpRightIcon}
                                className="shrink-0"
                            >
                                {t('API-Dokumentation öffnen')}
                            </Button>
                        </section>
                    </div>
                </main>
            </div>

            {/* A native modal dialog: focus moves in and back, Escape closes, and the page behind is inert. */}
            <dialog
                ref={lightbox}
                aria-label={zoomed ? zoomed.title : t('Screenshot')}
                onClose={() => setZoomed(null)}
                onClick={(event) => {
                    if (event.target === event.currentTarget) event.currentTarget.close();
                }}
                className="m-auto max-h-none max-w-none bg-transparent p-4 backdrop:bg-zinc-950/80 sm:p-8"
            >
                <div className="flex flex-col items-end gap-3">
                    <Button
                        variant="filled"
                        icon={XMarkIcon}
                        aria-label={t('Schließen')}
                        autoFocus
                        onClick={() => lightbox.current?.close()}
                    />
                    {zoomed ? (
                        <img
                            src={zoomed.image}
                            alt={zoomed.title}
                            width={zoomed.width}
                            height={zoomed.height}
                            className="h-auto max-h-[85vh] w-auto max-w-[90vw] rounded-lg object-contain shadow-plate"
                        />
                    ) : null}
                </div>
            </dialog>
        </>
    );
}

type Step = { number: number; image: string; width: number; height: number; title: string; description: string };

const requirements = (t: Translate) => [
    { icon: UserCircleIcon, text: t('Ein kostenloses Konto bei claude.ai') },
    { icon: IdentificationIcon, text: t('Ein Konto im EINUNDZWANZIG-Portal') },
    { icon: ClockIcon, text: t('Etwa 5 Minuten Zeit') },
];

const steps = (t: Translate): Step[] => [
    {
        number: 1,
        image: step1,
        width: 2863,
        height: 1548,
        title: t('Connectors öffnen'),
        description: t(
            'Öffne claude.ai und gehe zu deinem Profil. Wähle »Customize« und dann »Connectors«. Klicke oben auf das Plus-Symbol und anschließend auf »Add custom connector«.',
        ),
    },
    {
        number: 2,
        image: step2,
        width: 918,
        height: 873,
        title: t('Connector hinzufügen'),
        description: t(
            'Trage als Name »EINUNDZWANZIG PORTAL« ein und als URL die oben gezeigte Adresse. Die Felder unter »Advanced settings« lässt du leer. Klicke dann auf »Add«.',
        ),
    },
    {
        number: 3,
        image: step3,
        width: 2858,
        height: 1547,
        title: t('Verbindung herstellen'),
        description: t(
            'Der Connector erscheint nun in deiner Liste. Klicke auf »Connect«, um die Verbindung zu starten.',
        ),
    },
    {
        number: 4,
        image: step4,
        width: 833,
        height: 757,
        title: t('Anmelden & Zugriff erlauben'),
        description: t(
            'Du wirst zum EINUNDZWANZIG-Portal weitergeleitet. Melde dich an (zum Beispiel per Lightning) und klicke auf »Authorize«, um Claude den Zugriff zu erlauben.',
        ),
    },
    {
        number: 5,
        image: step5,
        width: 2406,
        height: 1502,
        title: t('Berechtigungen festlegen'),
        description: t(
            'Du kannst wählen, welche Aktionen Claude automatisch ausführen darf. Für lesende Werkzeuge ist »Always allow« praktisch. Vor schreibenden Aktionen wirst du sicherheitshalber gefragt.',
        ),
    },
    {
        number: 6,
        image: step6,
        width: 2792,
        height: 1543,
        title: t('Fertig – einfach loslegen!'),
        description: t(
            'Schreibe Claude jetzt in normaler Sprache, was du möchtest – zum Beispiel: »Ich möchte Dortmund zu meinen Meetups hinzufügen.« Claude sucht, prüft und legt alles für dich im Portal an.',
        ),
    },
];

const examples = (t: Translate) => [
    t('Füge mein Meetup in meiner Stadt hinzu.'),
    t('Lege einen neuen Termin für mein Meetup an.'),
    t('Zeige mir meine Veranstaltungsorte.'),
    t('Erstelle einen neuen Kurs mit Referent.'),
];

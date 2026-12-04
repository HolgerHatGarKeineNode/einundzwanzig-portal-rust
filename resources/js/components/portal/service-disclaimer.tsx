import { ShieldExclamationIcon } from '@fluxui-dev/react/icons';

import { Callout } from '@/components/portal/callout';
import { useTranslator } from '@/lib/translation';

/**
 * The old `<x-service-disclaimer>`, word for word. Its `animate-pulse` is gone: a warning that throbs forever is
 * decoration that competes with the list it guards, and the role and the icon already make it stand out. It sits
 * under the page's band, not above it: on a phone the full text was ~350px before the title. Below md only the
 * heading shows, the rest behind a native disclosure; the hidden copy is `display: none`, so it is read once.
 */
export function ServiceDisclaimer() {
    const { t } = useTranslator();
    const body = (
        <>
            <p>
                {t(
                    'Diese Einträge stammen von Plebs selbst – nicht von EINUNDZWANZIG geprüft, kuratiert oder empfohlen.',
                )}
            </p>
            <p className="mt-2 font-semibold">
                {t("Don't trust, verify: Prüfe jeden Service eigenständig auf Qualität und Sicherheit.")}
            </p>
            <ul className="mt-2 list-disc ps-5">
                <li>{t('Achte darauf, dass der Service stets die neueste Version der Software betreibt.')}</li>
                <li>{t('Validiere den Einsteller über sein npub.')}</li>
            </ul>
        </>
    );
    return (
        <Callout variant="warning" icon={ShieldExclamationIcon} role="alert">
            <Callout.Heading>{t('Keine Empfehlung von EINUNDZWANZIG')}</Callout.Heading>
            <Callout.Text>
                <details className="group md:hidden">
                    <summary className="cursor-pointer font-medium underline underline-offset-4 marker:text-warn">
                        {t('Hinweise lesen')}
                    </summary>
                    <div className="mt-2">{body}</div>
                </details>
                <div className="max-md:hidden">{body}</div>
            </Callout.Text>
        </Callout>
    );
}

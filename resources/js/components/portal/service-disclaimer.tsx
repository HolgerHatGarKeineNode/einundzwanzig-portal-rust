import { Callout } from '@fluxui-dev/react';
import { ShieldExclamationIcon } from '@fluxui-dev/react/icons';

import { useTranslator } from '@/lib/translation';

/**
 * The old `<x-service-disclaimer>`, word for word. Its `animate-pulse` is gone: a warning that throbs forever is
 * decoration that competes with the list it guards, and the role and the icon already make it stand out.
 */
export function ServiceDisclaimer() {
    const { t } = useTranslator();
    return (
        <Callout variant="warning" icon={ShieldExclamationIcon} role="alert" className="callout-warn">
            <Callout.Heading>{t('Keine Empfehlung von EINUNDZWANZIG')}</Callout.Heading>
            <Callout.Text>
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
            </Callout.Text>
        </Callout>
    );
}

import { Button, Heading, Modal, Text } from '@fluxui-dev/react';
import { ArrowLeftIcon, PencilIcon, TrashIcon } from '@fluxui-dev/react/icons';
import { router } from '@inertiajs/react';

import { bandFrame, ColourPanel } from '@/components/plate';
import { EmptyState } from '@/components/portal/empty-state';
import { detailAside, detailGrid, Panel } from '@/components/portal/section';
import { ServiceAccess } from '@/components/portal/service-access';
import { ServiceCreator } from '@/components/portal/service-creator';
import { ServiceDisclaimer } from '@/components/portal/service-disclaimer';
import { ServiceTypeLabel } from '@/components/portal/service-type-label';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import type { ServicesLandingpageProps } from '@/types/pages/services';

/** `services.landingpage`: what a service is, how to reach it, who listed it. */
export default function ServicesLandingpage({ seo, service, editUrl, deleteUrl, indexUrl }: ServicesLandingpageProps) {
    const { t } = useTranslator();
    return (
        <PublicPage seo={seo}>
            <ServiceDisclaimer />

            <header className={bandFrame}>
                <ColourPanel domain="services" />
                <div className="flex min-w-0 flex-col gap-6 p-6 sm:p-8 lg:px-10">
                    <div className="flex min-w-0 flex-col gap-2">
                        <Heading
                            level={1}
                            size="xl"
                            className="font-display text-3xl leading-display font-bold tracking-display wrap-anywhere sm:text-4xl lg:text-5xl"
                        >
                            {service.name}
                        </Heading>
                        {service.type ? <ServiceTypeLabel type={service.type} className="text-base" /> : null}
                    </div>
                    {editUrl || deleteUrl ? (
                        <div className="flex flex-wrap gap-2">
                            {editUrl ? (
                                <Button href={editUrl} variant="primary" icon={PencilIcon}>
                                    {t('Bearbeiten')}
                                </Button>
                            ) : null}
                            {deleteUrl ? <DeleteService url={deleteUrl} /> : null}
                        </div>
                    ) : null}
                </div>
            </header>

            <div className={detailGrid}>
                <div className="flex min-w-0 flex-col gap-6">
                    {service.intro ? (
                        <Panel level={2} title={t('Beschreibung')}>
                            <Text className="max-w-[72ch] whitespace-pre-wrap wrap-anywhere text-ink">
                                {service.intro}
                            </Text>
                        </Panel>
                    ) : null}
                    {service.contact ? (
                        <Panel level={2} title={t('Kontakt')}>
                            <Text className="max-w-[72ch] whitespace-pre-wrap wrap-anywhere text-ink">
                                {service.contact}
                            </Text>
                        </Panel>
                    ) : null}
                    {!service.intro && !service.contact ? (
                        <EmptyState>
                            <p className="font-semibold">{t('No description yet')}</p>
                            <p className="text-ink-muted">{t('How to reach the service is listed under Access.')}</p>
                        </EmptyState>
                    ) : null}
                </div>

                <aside className={detailAside}>
                    <Panel level={2} title={t('Zugriff')}>
                        <ServiceAccess service={service} />
                    </Panel>
                    <Panel level={2} title={t('Informationen')}>
                        <dl className="flex flex-col gap-4 text-sm">
                            <div className="flex flex-col gap-1">
                                <dt className="text-ink-muted">{t('Erstellt von')}</dt>
                                <dd>
                                    <ServiceCreator creator={service.created_by} />
                                </dd>
                            </div>
                            <div className="flex flex-col gap-1">
                                <dt className="text-ink-muted">{t('Erstellt am')}</dt>
                                <dd className="font-mono tabular-nums">{asDateTime(service.created_at)}</dd>
                            </div>
                            {service.updated_at ? (
                                <div className="flex flex-col gap-1">
                                    <dt className="text-ink-muted">{t('Zuletzt aktualisiert')}</dt>
                                    <dd className="font-mono tabular-nums">{asDateTime(service.updated_at)}</dd>
                                </div>
                            ) : null}
                        </dl>
                    </Panel>
                    <Button href={indexUrl} variant="ghost" icon={ArrowLeftIcon} className="w-full">
                        {t('Zurück zur Übersicht')}
                    </Button>
                </aside>
            </div>
        </PublicPage>
    );
}

function DeleteService({ url }: { url: string }) {
    const { t } = useTranslator();
    return (
        <>
            <Modal.Trigger name="delete-service">
                <Button variant="danger" icon={TrashIcon}>
                    {t('Löschen')}
                </Button>
            </Modal.Trigger>
            <Modal name="delete-service">
                <div className="flex flex-col gap-6">
                    <div className="flex flex-col gap-2">
                        <Heading size="lg">{t('Service löschen?')}</Heading>
                        <Text>
                            {t(
                                'Möchten Sie den Service wirklich löschen? Diese Aktion kann nicht rückgängig gemacht werden.',
                            )}
                        </Text>
                    </div>
                    <div className="flex justify-end gap-2">
                        <Modal.Close>
                            <Button variant="ghost">{t('Abbrechen')}</Button>
                        </Modal.Close>
                        <Button variant="danger" onClick={() => router.delete(url)}>
                            {t('Löschen')}
                        </Button>
                    </div>
                </div>
            </Modal>
        </>
    );
}

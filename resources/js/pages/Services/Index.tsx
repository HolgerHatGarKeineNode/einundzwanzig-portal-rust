import { Button, Table } from '@fluxui-dev/react';
import { CheckIcon, PlusIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import { Link, router } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { BandLead } from '@/components/portal/band-lead';
import { EmptyState, ResetSearch } from '@/components/portal/empty-state';
import { Pagination } from '@/components/portal/pagination';
import { SearchField } from '@/components/portal/search-field';
import { ServiceAccess } from '@/components/portal/service-access';
import { ServiceCreator } from '@/components/portal/service-creator';
import { ServiceDisclaimer } from '@/components/portal/service-disclaimer';
import { ServiceTypeLabel } from '@/components/portal/service-type-label';
import { cx } from '@/lib/cx';
import { asDateTime } from '@/lib/format';
import { serviceTypes, serviceTypeSwatch } from '@/lib/service-types';
import { PublicPage } from '@/layouts/public-page';
import { useTranslator } from '@/lib/translation';
import type { ServiceRow, ServicesIndexProps, ServiceType } from '@/types/pages/services';

/** `services.index`: the self-hosted services, filterable by one type at a time. */
export default function ServicesIndex({ seo, services, search, selectedType, createUrl }: ServicesIndexProps) {
    const { t, tChoice } = useTranslator();
    const filter = (type: ServiceType | null) => {
        const query: Record<string, string> = {};
        if (search) query.search = search;
        if (type) query.type = type;
        router.get(window.location.pathname, query, { preserveState: true, preserveScroll: true, replace: true });
    };

    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="services"
                title={t('Self Hosted Services')}
                description={
                    <BandLead
                        total={services.total}
                        label={tChoice('service|services', services.total)}
                        search={search}
                    >
                        {t('Services that Bitcoiners run themselves.')}
                    </BandLead>
                }
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            {t('Service erstellen')}
                        </Button>
                    ) : null
                }
            />
            <ServiceDisclaimer />
            <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
                <SearchField
                    value={search}
                    label={t('Search services')}
                    placeholder={t('Suche nach Services...')}
                    query={selectedType ? { type: selectedType } : {}}
                    className="md:ms-auto md:w-80"
                />
            </div>

            <div role="group" aria-label={t('Nach Service-Typ filtern')} className="flex flex-wrap gap-2">
                {serviceTypes.map((type) => {
                    const selected = selectedType === type.value;
                    return (
                        <button
                            key={type.value}
                            type="button"
                            data-testid="service-type-chip"
                            data-type={type.value}
                            data-selected={selected ? 'true' : 'false'}
                            aria-pressed={selected}
                            onClick={() => filter(selected ? null : type.value)}
                            className={cx(
                                'inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-full border px-4 text-sm font-medium transition-colors duration-(--duration-quick)',
                                selected
                                    ? 'border-ink bg-ink text-surface'
                                    : 'border-line-control bg-surface-raised text-ink hover:border-ink',
                            )}
                        >
                            {selected ? (
                                <CheckIcon variant="micro" className="size-4" aria-hidden />
                            ) : (
                                <span aria-hidden className={serviceTypeSwatch(type.value)} />
                            )}
                            {type.label}
                        </button>
                    );
                })}
                {selectedType ? (
                    <Button
                        variant="ghost"
                        icon={XMarkIcon}
                        data-testid="service-filter-reset"
                        onClick={() => filter(null)}
                    >
                        {t('Filter zurücksetzen')}
                    </Button>
                ) : null}
            </div>

            {services.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>{t('Name')}</Table.Column>
                        <Table.Column>{t('Typ')}</Table.Column>
                        <Table.Column>{t('Links')}</Table.Column>
                        <Table.Column>{t('Erstellt von')}</Table.Column>
                        <Table.Column>{t('Datum')}</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {services.data.map((service) => (
                            <Row key={service.id} service={service} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={services} />

            {services.data.length === 0 ? (
                <EmptyState action={search || selectedType ? <ResetSearch /> : null}>
                    <p className="font-semibold">{t('No services found')}</p>
                    <p className="text-ink-muted">
                        {search ? t('No results for “:search”.', { search }) : t('Nothing has been added here yet.')}
                    </p>
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

function Row({ service }: { service: ServiceRow }) {
    const { t } = useTranslator();
    return (
        <Table.Row>
            <Table.Cell variant="strong">
                <Link
                    href={service.url}
                    className="rounded-sm text-base font-semibold wrap-anywhere text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                >
                    {service.name}
                </Link>
            </Table.Cell>
            <Table.Cell>{service.type ? <ServiceTypeLabel type={service.type} /> : null}</Table.Cell>
            <Table.Cell>
                <ServiceAccess service={service} compact />
            </Table.Cell>
            <Table.Cell>
                <ServiceCreator creator={service.created_by} short />
            </Table.Cell>
            <Table.Cell>
                <dl className="flex flex-col gap-1 font-mono text-sm tabular-nums">
                    <div>
                        <dt className="sr-only">{t('Created at')}</dt>
                        <dd>{asDateTime(service.created_at)}</dd>
                    </div>
                    {service.updated_at ? (
                        <div className="text-ink-muted">
                            <dt className="inline">{t('Updated at')} </dt>
                            <dd className="inline">{asDateTime(service.updated_at)}</dd>
                        </div>
                    ) : null}
                </dl>
            </Table.Cell>
        </Table.Row>
    );
}

import { Button, Table } from '@fluxui-dev/react';
import { PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';

import { PlateHeader } from '@/components/plate';
import { BandLead } from '@/components/portal/band-lead';
import { EmptyState, ResetSearch } from '@/components/portal/empty-state';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { RegionChooser } from '@/components/portal/region-chooser';
import { SearchField } from '@/components/portal/search-field';
import { PublicPage } from '@/layouts/public-page';
import { limit, numberFormat } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import type { CitiesIndexProps, CityRow } from '@/types/pages/cities';

/** `cities.index` and `cities.index-region`. */
export default function CitiesIndex({ seo, cities, search, regionName, regionChooser, createUrl }: CitiesIndexProps) {
    const { t, tChoice } = useTranslator();
    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="cities"
                title={regionName ? t('Cities in :region', { region: regionName }) : t('Cities')}
                description={
                    <BandLead total={cities.total} label={tChoice('city|cities', cities.total)} search={search}>
                        {t('The places where meetups and courses take place.')}
                    </BandLead>
                }
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            {t('Create City')}
                        </Button>
                    ) : null
                }
            />
            <div className="flex flex-col gap-3 md:flex-row md:items-center">
                <RegionChooser chooser={regionChooser} className="md:w-64" />
                <SearchField
                    value={search}
                    label={t('Search cities')}
                    placeholder={t('Search cities...')}
                    className="md:ms-auto md:w-80"
                />
            </div>

            {cities.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>{t('Name')}</Table.Column>
                        <Table.Column>{t('Country')}</Table.Column>
                        <Table.Column align="end">{t('Population')}</Table.Column>
                        <Table.Column>{t('Created By')}</Table.Column>
                        <Table.Column>{t('Actions')}</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {cities.data.map((city) => (
                            <Row key={city.id} city={city} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={cities} />

            {cities.data.length === 0 ? (
                <EmptyState action={search ? <ResetSearch /> : null}>
                    <p className="font-semibold">{t('No cities found')}</p>
                    <p className="text-ink-muted">
                        {search ? t('No results for “:search”.', { search }) : t('Nothing has been added here yet.')}
                    </p>
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

function Row({ city }: { city: CityRow }) {
    const { t } = useTranslator();
    return (
        <Table.Row>
            <Table.Cell variant="strong">
                <div className="flex flex-col">
                    <span className="font-semibold wrap-anywhere">{city.name}</span>
                    {city.region ? <span className="text-sm text-ink-muted">{city.region}</span> : null}
                </div>
            </Table.Cell>
            <Table.Cell>{city.country}</Table.Cell>
            <Table.Cell align="end" className="font-mono tabular-nums" data-label={t('Population')}>
                {city.population !== null ? (
                    <>
                        {numberFormat(city.population)}
                        {city.population_date ? (
                            <span className="text-ink-muted">{` (${city.population_date})`}</span>
                        ) : null}
                    </>
                ) : null}
            </Table.Cell>
            <Table.Cell>{city.created_by ? limit(city.created_by, 30) : null}</Table.Cell>
            <Table.Cell>
                {city.edit_url ? (
                    <Button href={city.edit_url} size="sm" variant="filled" icon={PencilIcon}>
                        {t('Edit')}
                    </Button>
                ) : (
                    <GuestLogin />
                )}
            </Table.Cell>
        </Table.Row>
    );
}

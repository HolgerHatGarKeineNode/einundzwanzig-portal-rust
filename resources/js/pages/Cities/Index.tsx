import { Button, Table } from '@fluxui-dev/react';
import { PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';

import { PlateHeader } from '@/components/plate';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { RegionChooser } from '@/components/portal/region-chooser';
import { SearchField } from '@/components/portal/search-field';
import { PublicPage } from '@/layouts/public-page';
import { limit, numberFormat } from '@/lib/format';
import type { CitiesIndexProps, CityRow } from '@/types/pages/cities';

/** `cities.index` and `cities.index-region`. */
export default function CitiesIndex({ seo, cities, search, regionName, regionChooser, createUrl }: CitiesIndexProps) {
    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="cities"
                title={regionName ? `Städte in ${regionName}` : 'Städte'}
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            Stadt anlegen
                        </Button>
                    ) : null
                }
            />
            <div className="flex flex-col gap-3 md:flex-row md:items-center">
                <RegionChooser chooser={regionChooser} className="md:w-64" />
                <SearchField
                    value={search}
                    label="Städte durchsuchen"
                    placeholder="Suche nach Städten..."
                    className="md:ms-auto md:w-80"
                />
            </div>

            {cities.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>Name</Table.Column>
                        <Table.Column>Land</Table.Column>
                        <Table.Column align="end">Einwohnerzahl</Table.Column>
                        <Table.Column>Erstellt von</Table.Column>
                        <Table.Column>Aktionen</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {cities.data.map((city) => (
                            <Row key={city.id} city={city} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={cities} />
        </PublicPage>
    );
}

function Row({ city }: { city: CityRow }) {
    return (
        <Table.Row>
            <Table.Cell variant="strong">
                <div className="flex flex-col">
                    <span className="font-semibold wrap-anywhere">{city.name}</span>
                    {city.region ? <span className="text-sm text-ink-muted">{city.region}</span> : null}
                </div>
            </Table.Cell>
            <Table.Cell>{city.country}</Table.Cell>
            <Table.Cell align="end" className="font-mono tabular-nums">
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
                        Bearbeiten
                    </Button>
                ) : (
                    <GuestLogin />
                )}
            </Table.Cell>
        </Table.Row>
    );
}

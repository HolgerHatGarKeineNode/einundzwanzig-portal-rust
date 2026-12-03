import { Badge, Button, Table } from '@fluxui-dev/react';
import { PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';

import { PlateHeader } from '@/components/plate';
import { BandLead } from '@/components/portal/band-lead';
import { DateChip } from '@/components/portal/date-chip';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { EmptyState, ResetSearch } from '@/components/portal/empty-state';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { SearchField } from '@/components/portal/search-field';
import { ChannelLinks, personChannels } from '@/components/portal/social-links';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime, choice } from '@/lib/format';
import type { LecturerRow, LecturersIndexProps } from '@/types/pages/courses';

/** `lecturers.index`. */
export default function LecturersIndex({ seo, lecturers, search, createUrl }: LecturersIndexProps) {
    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="lecturers"
                title="Dozenten"
                description={
                    <BandLead total={lecturers.total} one="Dozent" many="Dozenten" search={search}>
                        Die Menschen hinter den Kursen.
                    </BandLead>
                }
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            Dozenten anlegen
                        </Button>
                    ) : null
                }
            />
            <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
                <SearchField
                    value={search}
                    label="Dozenten durchsuchen"
                    placeholder="Suche nach Dozenten..."
                    className="md:ms-auto md:w-80"
                />
            </div>

            {lecturers.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>Name</Table.Column>
                        <Table.Column>Nächster Termin</Table.Column>
                        <Table.Column>Kurse</Table.Column>
                        <Table.Column>Links</Table.Column>
                        <Table.Column>Aktionen</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {lecturers.data.map((lecturer) => (
                            <Row key={lecturer.id} lecturer={lecturer} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={lecturers} />

            {lecturers.data.length === 0 ? (
                <EmptyState action={search ? <ResetSearch /> : null}>
                    <p className="font-semibold">Keine Dozenten gefunden</p>
                    <p className="text-ink-muted">
                        {search ? `Für „${search}“ gibt es keinen Treffer.` : 'Hier ist noch nichts eingetragen.'}
                    </p>
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

function Row({ lecturer }: { lecturer: LecturerRow }) {
    return (
        <Table.Row>
            <Table.Cell variant="strong">
                <div className="flex items-center gap-4">
                    <EntityAvatar
                        src={lecturer.avatar}
                        domain="lecturers"
                        muted={!lecturer.active}
                        className="size-12 rounded-full"
                    />
                    <div className="flex min-w-0 flex-col items-start gap-1">
                        <span className="font-semibold wrap-anywhere">{lecturer.name}</span>
                        {lecturer.active ? (
                            <Badge size="sm" color="green">
                                Aktiv
                            </Badge>
                        ) : (
                            <Badge size="sm" color="zinc">
                                Inaktiv
                            </Badge>
                        )}
                    </div>
                </div>
            </Table.Cell>
            <Table.Cell>
                {lecturer.next_event ? (
                    <div className="flex flex-col items-start gap-1">
                        <DateChip
                            domain="courseEvents"
                            href={lecturer.next_event.course_url}
                            aria-label={`${lecturer.next_event.course_name}, ${asDateTime(lecturer.next_event.start)}`}
                        >
                            {asDateTime(lecturer.next_event.start)}
                        </DateChip>
                        {lecturer.more_events > 0 ? (
                            <span className="text-sm text-ink-muted">
                                +{choice(lecturer.more_events, ':count weiterer Termin', ':count weitere Termine')}
                            </span>
                        ) : null}
                    </div>
                ) : (
                    <span className="text-sm text-ink-muted">Kein Termin geplant</span>
                )}
            </Table.Cell>
            <Table.Cell>
                <Badge size="sm">{`${lecturer.courses_count} Kurse`}</Badge>
            </Table.Cell>
            <Table.Cell>
                <ChannelLinks channels={personChannels(lecturer)} owner={lecturer.name} />
            </Table.Cell>
            <Table.Cell>
                {lecturer.edit_url ? (
                    <Button href={lecturer.edit_url} size="sm" variant="filled" icon={PencilIcon}>
                        Bearbeiten
                    </Button>
                ) : (
                    <GuestLogin />
                )}
            </Table.Cell>
        </Table.Row>
    );
}

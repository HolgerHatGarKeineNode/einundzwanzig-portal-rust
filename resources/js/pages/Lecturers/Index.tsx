import { Badge, Button, Table } from '@fluxui-dev/react';
import { PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';

import { StatusBadge } from '@/components/portal/status-badge';
import { PageHeader } from '@/components/page-header';
import { BandLead } from '@/components/portal/band-lead';
import { DateChip } from '@/components/portal/date-chip';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { EmptyState, ResetSearch } from '@/components/portal/empty-state';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { SearchField } from '@/components/portal/search-field';
import { ChannelLinks, personChannels } from '@/components/portal/social-links';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime } from '@/lib/format';
import { useShared } from '@/lib/shared';
import { useTranslator } from '@/lib/translation';
import type { LecturerRow, LecturersIndexProps } from '@/types/pages/courses';

/** `lecturers.index`. */
export default function LecturersIndex({ seo, lecturers, search, createUrl }: LecturersIndexProps) {
    const { t, tChoice } = useTranslator();
    const { auth } = useShared();
    // As on the meetups index: a signed-in visitor who may edit no row gets no empty Actions column.
    const actions = !auth.user || lecturers.data.some((lecturer) => lecturer.edit_url);
    return (
        <PublicPage seo={seo}>
            <PageHeader
                title={t('Dozenten')}
                description={
                    <BandLead
                        total={lecturers.total}
                        label={tChoice('lecturer|lecturers', lecturers.total)}
                        search={search}
                    >
                        {t('The people behind the courses.')}
                    </BandLead>
                }
                actions={
                    createUrl ? (
                        <Button href={createUrl} variant="primary" icon={PlusIcon}>
                            {t('Dozenten anlegen')}
                        </Button>
                    ) : null
                }
            />
            <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
                <SearchField
                    value={search}
                    label={t('Search lecturers')}
                    placeholder={t('Suche nach Dozenten...')}
                    className="md:ms-auto md:w-80"
                />
            </div>

            {lecturers.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>{t('Name')}</Table.Column>
                        <Table.Column>{t('Nächster Termin')}</Table.Column>
                        <Table.Column>{t('Kurse')}</Table.Column>
                        <Table.Column>{t('Links')}</Table.Column>
                        {actions ? <Table.Column>{t('Aktionen')}</Table.Column> : null}
                    </Table.Columns>
                    <Table.Rows>
                        {lecturers.data.map((lecturer) => (
                            <Row key={lecturer.id} lecturer={lecturer} actions={actions} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={lecturers} />

            {lecturers.data.length === 0 ? (
                <EmptyState action={search ? <ResetSearch /> : null}>
                    <p className="font-semibold">{t('No lecturers found')}</p>
                    <p className="text-ink-muted">
                        {search ? t('No results for “:search”.', { search }) : t('Nothing has been added here yet.')}
                    </p>
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

export function Row({ lecturer, actions }: { lecturer: LecturerRow; actions: boolean }) {
    const { t, tChoice } = useTranslator();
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
                        {lecturer.active ? null : (
                            <StatusBadge size="sm" tone="neutral">
                                {t('Inaktiv')}
                            </StatusBadge>
                        )}
                    </div>
                </div>
            </Table.Cell>
            <Table.Cell>
                {lecturer.next_event ? (
                    <div className="flex flex-col items-start gap-1">
                        <DateChip
                            href={lecturer.next_event.course_url}
                            aria-label={`${lecturer.next_event.course_name}, ${asDateTime(lecturer.next_event.start)}`}
                        >
                            {asDateTime(lecturer.next_event.start)}
                        </DateChip>
                        {lecturer.more_events > 0 ? (
                            <span className="text-sm text-ink-muted">
                                +{tChoice(':count weiterer Termin|:count weitere Termine', lecturer.more_events)}
                            </span>
                        ) : null}
                    </div>
                ) : (
                    <span className="text-sm text-ink-muted">{t('No date planned')}</span>
                )}
            </Table.Cell>
            <Table.Cell>
                <Badge size="sm">{tChoice(':count Kurs|:count Kurse', lecturer.courses_count)}</Badge>
            </Table.Cell>
            <Table.Cell>
                <ChannelLinks channels={personChannels(lecturer, t)} owner={lecturer.name} />
            </Table.Cell>
            {actions ? (
                <Table.Cell>
                    {lecturer.edit_url ? (
                        <Button href={lecturer.edit_url} size="sm" icon={PencilIcon}>
                            {t('Bearbeiten')}
                        </Button>
                    ) : (
                        <GuestLogin />
                    )}
                </Table.Cell>
            ) : null}
        </Table.Row>
    );
}

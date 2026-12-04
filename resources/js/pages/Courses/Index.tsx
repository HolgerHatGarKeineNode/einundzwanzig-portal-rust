import { Avatar, Button, Table, Text } from '@fluxui-dev/react';
import { CalendarIcon, PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { BandLead } from '@/components/portal/band-lead';
import { DateChip } from '@/components/portal/date-chip';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { EmptyState, ResetSearch } from '@/components/portal/empty-state';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { SearchField } from '@/components/portal/search-field';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime, plainText } from '@/lib/format';
import { useTranslator } from '@/lib/translation';
import type { CourseRow, CoursesIndexProps } from '@/types/pages/courses';

/** `courses.index`: courses with a date in the country. */
export default function CoursesIndex({ seo, courses, search, createUrl }: CoursesIndexProps) {
    const { t, tChoice } = useTranslator();
    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="courses"
                title={t('Kurse')}
                description={
                    <BandLead total={courses.total} label={tChoice('course|courses', courses.total)} search={search}>
                        {t('Bitcoin courses with their dates and lecturers.')}
                    </BandLead>
                }
                actions={
                    <Button href={createUrl} variant="primary" icon={PlusIcon}>
                        {t('Neuer Kurs')}
                    </Button>
                }
            />
            <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
                <SearchField
                    value={search}
                    label={t('Search courses')}
                    placeholder={t('Suche nach Kursen...')}
                    className="md:ms-auto md:w-80"
                />
            </div>

            {courses.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>{t('Name')}</Table.Column>
                        <Table.Column>{t('Dozent')}</Table.Column>
                        <Table.Column>{t('Nächster Termin')}</Table.Column>
                        <Table.Column>{t('Aktionen')}</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {courses.data.map((course) => (
                            <Row key={course.id} course={course} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={courses} />

            {courses.data.length === 0 ? (
                <EmptyState action={search ? <ResetSearch /> : null}>
                    <p className="font-semibold">{t('No courses found')}</p>
                    <p className="text-ink-muted">
                        {search ? t('No results for “:search”.', { search }) : t('Nothing has been added here yet.')}
                    </p>
                </EmptyState>
            ) : null}
        </PublicPage>
    );
}

function Row({ course }: { course: CourseRow }) {
    const { t } = useTranslator();
    return (
        <Table.Row>
            <Table.Cell variant="strong">
                <div className="flex items-center gap-4">
                    <Link href={course.url} tabIndex={-1} aria-hidden className="plate-live rounded-lg">
                        <EntityAvatar src={course.logo} domain="courses" className="size-16" />
                    </Link>
                    <div className="flex min-w-0 flex-col gap-1">
                        <Link
                            href={course.url}
                            className="rounded-sm text-base font-semibold wrap-anywhere text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                        >
                            {course.name}
                        </Link>
                        {course.description && plainText(course.description) ? (
                            <Text size="sm" className="line-clamp-2 max-w-[60ch] text-ink-muted">
                                {plainText(course.description)}
                            </Text>
                        ) : null}
                    </div>
                </div>
            </Table.Cell>
            <Table.Cell>
                {course.lecturer ? (
                    <span className="flex items-center gap-2">
                        <Avatar
                            size="sm"
                            circle
                            name={course.lecturer.name}
                            src={course.lecturer.avatar ?? undefined}
                            alt=""
                        />
                        <span>{course.lecturer.name}</span>
                    </span>
                ) : null}
            </Table.Cell>
            <Table.Cell>
                {course.next_event ? (
                    <DateChip domain="courseEvents" href={course.url}>
                        {asDateTime(course.next_event.start)}
                    </DateChip>
                ) : (
                    <span className="text-sm text-ink-muted">{t('No date planned')}</span>
                )}
            </Table.Cell>
            <Table.Cell>
                <div className="flex flex-col items-start gap-2">
                    {course.edit_url ? (
                        <Button href={course.edit_url} size="sm" variant="filled" icon={PencilIcon}>
                            {t('Bearbeiten')}
                        </Button>
                    ) : null}
                    {course.create_event_url ? (
                        <Button href={course.create_event_url} size="sm" variant="filled" icon={CalendarIcon}>
                            {t('Neues Event erstellen')}
                        </Button>
                    ) : null}
                    {!course.edit_url && !course.create_event_url ? <GuestLogin /> : null}
                </div>
            </Table.Cell>
        </Table.Row>
    );
}

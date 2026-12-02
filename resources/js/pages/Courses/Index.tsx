import { Avatar, Button, Table, Text } from '@fluxui-dev/react';
import { CalendarIcon, PencilIcon, PlusIcon } from '@fluxui-dev/react/icons';
import { Link } from '@inertiajs/react';

import { PlateHeader } from '@/components/plate';
import { DateChip } from '@/components/portal/date-chip';
import { EntityAvatar } from '@/components/portal/entity-avatar';
import { GuestLogin } from '@/components/portal/guest-login';
import { Pagination } from '@/components/portal/pagination';
import { SearchField } from '@/components/portal/search-field';
import { PublicPage } from '@/layouts/public-page';
import { asDateTime, limit } from '@/lib/format';
import type { CourseRow, CoursesIndexProps } from '@/types/pages/courses';

/** `courses.index`: courses with a date in the country. */
export default function CoursesIndex({ seo, courses, search, createUrl }: CoursesIndexProps) {
    return (
        <PublicPage seo={seo}>
            <PlateHeader
                domain="courses"
                title="Kurse"
                actions={
                    <Button href={createUrl} variant="primary" icon={PlusIcon}>
                        Neuer Kurs
                    </Button>
                }
            />
            <SearchField
                value={search}
                label="Kurse durchsuchen"
                placeholder="Suche nach Kursen..."
                className="md:ms-auto md:w-80"
            />

            {courses.data.length > 0 ? (
                <Table className="table-auto whitespace-normal" containerClassName="table-stack">
                    <Table.Columns>
                        <Table.Column>Name</Table.Column>
                        <Table.Column>Dozent</Table.Column>
                        <Table.Column>Nächster Termin</Table.Column>
                        <Table.Column>Aktionen</Table.Column>
                    </Table.Columns>
                    <Table.Rows>
                        {courses.data.map((course) => (
                            <Row key={course.id} course={course} />
                        ))}
                    </Table.Rows>
                </Table>
            ) : null}

            <Pagination paginator={courses} />
        </PublicPage>
    );
}

function Row({ course }: { course: CourseRow }) {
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
                            title={course.name}
                            className="rounded-sm text-base font-semibold wrap-anywhere text-ink underline decoration-line-strong underline-offset-4 hover:decoration-accent-content"
                        >
                            {limit(course.name, 30)}
                        </Link>
                        {course.description ? (
                            <Text size="sm" className="text-ink-muted">
                                {limit(course.description, 60)}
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
                ) : null}
            </Table.Cell>
            <Table.Cell>
                <div className="flex flex-col items-start gap-2">
                    {course.edit_url ? (
                        <Button href={course.edit_url} size="sm" variant="filled" icon={PencilIcon}>
                            Bearbeiten
                        </Button>
                    ) : null}
                    {course.create_event_url ? (
                        <Button href={course.create_event_url} size="sm" variant="filled" icon={CalendarIcon}>
                            Neues Event erstellen
                        </Button>
                    ) : null}
                    {!course.edit_url && !course.create_event_url ? <GuestLogin /> : null}
                </div>
            </Table.Cell>
        </Table.Row>
    );
}

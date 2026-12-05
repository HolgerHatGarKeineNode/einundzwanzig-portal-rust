import { Button, Input, Select, Switch, Text, Textarea, Tooltip } from '@fluxui-dev/react';
import {
    ArrowsPointingOutIcon,
    ChevronDownIcon,
    ChevronUpIcon,
    ClockIcon,
    ExclamationTriangleIcon,
    MagnifyingGlassIcon,
} from '@fluxui-dev/react/icons';
import { router, useForm } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { PageHeader } from '@/components/page-header';
import { StatusBadge } from '@/components/portal/status-badge';
import { Callout } from '@/components/portal/callout';
import { Tab, Tabs } from '@/components/flux-gaps/tabs';
import { Section } from '@/components/portal/section';
import { TagIcon } from '@/components/portal/tag-icon';
import { CommitmentBadge } from '@/components/portal/tag-picker';
import { PublicPage } from '@/layouts/public-page';
import { cx } from '@/lib/cx';
import { useShared } from '@/lib/shared';
import { type Translate, useTranslator } from '@/lib/translation';
import type {
    ModerationLanguage,
    ModerationPendingRow,
    ModerationVocabularyRow,
    TagsModerationProps,
} from '@/types/pages/tags';

const typeRank = (type: string | null) => ({ meetup_event: 0, course: 1, library_item: 2 })[type ?? ''] ?? 3;
const typeLabel = (type: string | null, t: Translate) =>
    ({ meetup_event: t('Veranstaltungen'), course: t('Kurse'), library_item: t('Bibliothek') })[type ?? ''] ??
    t('Sonstige');

/** `tags.moderation`: the editors' queue of suggestions and the vocabulary with the picker's resting list. */
export default function TagsModeration({
    seo,
    tab: initialTab,
    pending,
    vocabulary,
    editLocale: initialLocale,
    locales,
    languages,
    totalEvents,
    icons,
    reorderStatus,
    baseUrl,
}: TagsModerationProps) {
    const { t } = useTranslator();
    const { status } = useShared();
    const [tab, setTab] = useState(initialTab);
    // `editLocale` of the PHP page: the switch sets it for the editor and for every row's description line.
    const [editLocale, setEditLocale] = useState(initialLocale);
    const [filter, setFilter] = useState('');
    const [editing, setEditing] = useState<number | null>(null);
    const needle = filter.trim().toLowerCase();
    const shown = vocabulary.filter(
        (tag) =>
            needle === '' ||
            Object.values(tag.names).some((name) => name.toLowerCase().includes(needle)) ||
            tag.icon.toLowerCase().includes(needle),
    );
    const groups = [...new Set(shown.map((tag) => tag.type))]
        .sort((a, b) => typeRank(a) - typeRank(b))
        .map((type) => ({ type, tags: shown.filter((tag) => tag.type === type) }));
    const featuredCount = vocabulary.filter((tag) => tag.featured).length;
    const options = { preserveScroll: true };
    const editorFor = (tag: ModerationPendingRow | ModerationVocabularyRow) =>
        editing === tag.id ? (
            <TagEditor
                tag={vocabulary.find((each) => each.id === tag.id) ?? tag}
                url={`${baseUrl}/${tag.id}`}
                editLocale={editLocale}
                onEditLocaleChange={setEditLocale}
                locales={locales}
                languages={languages}
                icons={icons}
                onClose={() => setEditing(null)}
            />
        ) : null;

    return (
        <PublicPage seo={seo}>
            <div className="mx-auto flex w-full max-w-7xl flex-col gap-6">
                <PageHeader
                    title={t('Tags verwalten')}
                    description={t(
                        'Vorschläge freigeben, Symbole und Beschreibungen pflegen und festlegen, was der Picker im Ruhezustand anbietet.',
                    )}
                />
                {status ? <Callout variant="success">{status}</Callout> : null}

                <Tab.Group value={tab} onValueChange={(value) => setTab(value as typeof tab)}>
                    <Tabs aria-label={t('Tags verwalten')}>
                        <Tab name="pending" data-testid="tab-pending">
                            {t('Vorschläge (:count)', { count: pending.length })}
                        </Tab>
                        <Tab name="vocabulary" data-testid="tab-vocabulary">
                            {t('Vokabular (:count)', { count: vocabulary.length })}
                        </Tab>
                    </Tabs>

                    <Tab.Panel name="pending" className="flex flex-col gap-4 pt-4">
                        <Text className="max-w-prose">
                            {t(
                                'Vorschläge von Nutzern ohne Redaktionsrecht. Bis zur Freigabe sind sie nur am eigenen Event des Vorschlagenden sichtbar.',
                            )}
                        </Text>
                        {pending.length === 0 ? (
                            <Callout data-testid="moderation-empty">{t('Keine offenen Vorschläge.')}</Callout>
                        ) : (
                            <div className="flex flex-col gap-3" data-testid="moderation-list">
                                {pending.map((tag) => (
                                    <Row key={tag.id} tag={tag} icons={icons} editor={editorFor(tag)}>
                                        <Text className="text-sm">
                                            {tag.type ?? '—'} · {tag.creator ?? t('unbekannt')} · {tag.createdAt ?? ''}
                                        </Text>
                                        <Actions>
                                            <Button
                                                size="sm"
                                                variant="ghost"
                                                data-testid={`edit-${tag.id}`}
                                                onClick={() => setEditing(tag.id)}
                                            >
                                                {t('Bearbeiten')}
                                            </Button>
                                            <Button
                                                size="sm"
                                                variant="primary"
                                                data-testid={`approve-${tag.id}`}
                                                onClick={() =>
                                                    router.post(`${baseUrl}/${tag.id}/approval`, {}, options)
                                                }
                                            >
                                                {t('Freigeben')}
                                            </Button>
                                            <Button
                                                size="sm"
                                                variant="danger"
                                                data-testid={`reject-${tag.id}`}
                                                onClick={() => router.delete(`${baseUrl}/${tag.id}`, options)}
                                            >
                                                {t('Ablehnen')}
                                            </Button>
                                        </Actions>
                                    </Row>
                                ))}
                            </div>
                        )}
                    </Tab.Panel>

                    <Tab.Panel name="vocabulary" className="flex flex-col gap-3 pt-4">
                        {featuredCount === 0 ? (
                            <Callout variant="warning" icon={ExclamationTriangleIcon} data-testid="no-featured-warning">
                                {t(
                                    'Kein Tag ist empfohlen. Der Picker zeigt im Ruhezustand nichts an, bis jemand tippt.',
                                )}
                            </Callout>
                        ) : null}
                        {/* The status line stays reserved (min-h-5): appearing text must not shift the move buttons. */}
                        <div className="flex flex-col gap-1">
                            <Input
                                icon={MagnifyingGlassIcon}
                                label={t('Vokabular durchsuchen')}
                                placeholder={t('Name oder Symbolname')}
                                data-testid="vocabulary-filter"
                                value={filter}
                                onChange={(change) => setFilter(change.target.value)}
                            />
                            <div
                                aria-live="polite"
                                className="min-h-5 text-sm text-ink-muted"
                                data-testid="reorder-status"
                            >
                                {reorderStatus}
                            </div>
                        </div>

                        {groups.length === 0 ? (
                            <Callout data-testid="vocabulary-empty">{t('Keine Treffer.')}</Callout>
                        ) : null}
                        {groups.map(({ type, tags }, index) => {
                            const featured = tags
                                .filter((tag) => tag.featured)
                                .sort((a, b) => (a.orderColumn ?? 0) - (b.orderColumn ?? 0));
                            const rest = tags
                                .filter((tag) => !tag.featured)
                                .sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
                            const key = type ?? 'none';
                            const described = tags.filter((tag) => Object.keys(tag.descriptions).length > 0).length;

                            return (
                                <Section
                                    key={key}
                                    title={typeLabel(type, t)}
                                    className={index > 0 ? 'mt-6' : undefined}
                                >
                                    <Text className="-mt-2 text-sm" data-testid={`described-count-${key}`}>
                                        {t(':described von :count mit Beschreibung', { described, count: tags.length })}
                                    </Text>
                                    {featured.length > 0 ? (
                                        <>
                                            <Text className="text-sm font-medium text-ink">
                                                {t('Empfohlen — in dieser Reihenfolge im Ruhezustand des Pickers.')}
                                            </Text>
                                            <div className="flex flex-col gap-2" data-testid={`featured-list-${key}`}>
                                                {featured.map((tag, index) => (
                                                    <VocabularyRow
                                                        key={tag.id}
                                                        tag={tag}
                                                        icons={icons}
                                                        editLocale={editLocale}
                                                        totalEvents={totalEvents}
                                                        baseUrl={baseUrl}
                                                        position={index + 1}
                                                        total={featured.length}
                                                        onEdit={() => setEditing(tag.id)}
                                                        editor={editorFor(tag)}
                                                    />
                                                ))}
                                            </div>
                                        </>
                                    ) : null}
                                    {rest.length > 0 ? (
                                        <>
                                            <Text className="mt-2 text-sm font-medium text-ink">{t('Weitere')}</Text>
                                            {/* A grid, not a 1000-row column: ~60 short tags fill the list width. */}
                                            <div
                                                className="grid grid-cols-[repeat(auto-fill,minmax(18rem,1fr))] gap-2"
                                                data-testid={`rest-list-${key}`}
                                            >
                                                {rest.map((tag) => (
                                                    <VocabularyRow
                                                        key={tag.id}
                                                        tag={tag}
                                                        icons={icons}
                                                        editLocale={editLocale}
                                                        totalEvents={totalEvents}
                                                        baseUrl={baseUrl}
                                                        position={0}
                                                        total={0}
                                                        onEdit={() => setEditing(tag.id)}
                                                        editor={editorFor(tag)}
                                                    />
                                                ))}
                                            </div>
                                        </>
                                    ) : null}
                                </Section>
                            );
                        })}
                    </Tab.Panel>
                </Tab.Group>
            </div>
        </PublicPage>
    );
}

function Row({
    tag,
    icons,
    lead,
    editor,
    children,
}: {
    tag: Pick<ModerationPendingRow, 'id' | 'name' | 'icon' | 'commitment'>;
    icons: string[];
    lead?: ReactNode;
    editor: ReactNode;
    children: ReactNode;
}) {
    const { t } = useTranslator();
    return (
        <div
            data-testid={`tag-row-${tag.id}`}
            className={cx(
                'flex flex-wrap items-center gap-x-3 gap-y-3 rounded-lg border border-line bg-surface-raised px-3 py-2',
                editor ? 'col-span-full' : null,
            )}
        >
            {lead}
            <TagIcon name={tag.icon} className="size-5 shrink-0 text-ink-muted" />
            <div className="min-w-0 flex-1 basis-48">
                <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
                    <span className="min-w-0 font-medium wrap-anywhere text-ink">{tag.name}</span>
                    {tag.commitment ? <CommitmentBadge testId={`commitment-${tag.id}`} /> : null}
                    {tag.icon && !icons.includes(tag.icon) ? (
                        <StatusBadge
                            size="sm"
                            tone="danger"
                            icon={ExclamationTriangleIcon}
                            data-testid={`icon-unresolvable-${tag.id}`}
                        >
                            {t(':icon — nicht auflösbar', { icon: tag.icon ?? '' })}
                        </StatusBadge>
                    ) : null}
                </div>
                {children}
            </div>
            {editor ? (
                <div className="w-full border-t border-line pt-3" data-testid="tag-editor">
                    {editor}
                </div>
            ) : null}
        </div>
    );
}

function Actions({ children }: { children: ReactNode }) {
    return <div className="ms-auto flex shrink-0 items-center gap-3">{children}</div>;
}

function VocabularyRow({
    tag,
    icons,
    editLocale,
    totalEvents,
    baseUrl,
    position,
    total,
    onEdit,
    editor,
}: {
    tag: ModerationVocabularyRow;
    icons: string[];
    editLocale: string;
    totalEvents: number;
    baseUrl: string;
    position: number;
    total: number;
    onEdit: () => void;
    editor: ReactNode;
}) {
    const { t } = useTranslator();
    const options = { preserveScroll: true };
    const described = Object.keys(tag.descriptions);
    const move = (to: number) => router.put(`${baseUrl}/${tag.id}/position`, { position: to }, options);
    const lead =
        position > 0 ? (
            <span className="flex w-8 shrink-0 items-center justify-end gap-1 text-sm text-ink-muted">
                <span aria-hidden="true">●</span>
                <span aria-hidden="true">{position}</span>
                <span className="sr-only">{t('Position :position von :total', { position, total })}</span>
            </span>
        ) : (
            <span className="w-4 shrink-0 text-center text-sm text-ink-muted">
                <span aria-hidden="true">○</span>
                <span className="sr-only">{t('nicht empfohlen')}</span>
            </span>
        );

    return (
        <Row tag={tag} icons={icons} lead={lead} editor={editor}>
            {described.length > 0 ? (
                <>
                    <Text className="line-clamp-2 text-sm">
                        {tag.descriptions[editLocale] ?? tag.descriptions[described[0]]}
                    </Text>
                    {described.includes(editLocale) ? null : (
                        <Text className="flex items-center gap-1 text-sm">
                            <span aria-hidden="true">└</span>
                            <span>{t('nur auf :lang vorhanden', { lang: described.join(', ').toUpperCase() })}</span>
                        </Text>
                    )}
                </>
            ) : null}
            {/* Issue #149's evidence line: display only, the thresholds feed no filter and no action. */}
            {tag.usage > 0 || tag.tooBroad || tag.tooRare ? (
                <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1">
                    {tag.usage > 0 ? (
                        <span className="text-sm text-ink-muted" data-testid={`usage-${tag.id}`}>
                            <span className="sr-only">{t(':count-mal verwendet', { count: tag.usage })}</span>
                            <span aria-hidden="true">{`${tag.usage}×`}</span>
                        </span>
                    ) : null}
                    {tag.tooBroad ? (
                        <Tooltip
                            content={t('Klebt auf :percent % aller :count Events — als Filter kaum noch brauchbar.', {
                                percent: tag.eventSharePercent,
                                count: totalEvents,
                            })}
                        >
                            <StatusBadge
                                size="sm"
                                tone="warn"
                                icon={ArrowsPointingOutIcon}
                                data-testid={`too-broad-${tag.id}`}
                            >
                                {t('zu breit')}
                            </StatusBadge>
                        </Tooltip>
                    ) : null}
                    {tag.tooRare ? (
                        <Tooltip content={t(':count× genutzt in den letzten 12 Monaten.', { count: tag.recentUsage })}>
                            <StatusBadge size="sm" tone="warn" icon={ClockIcon} data-testid={`too-rare-${tag.id}`}>
                                {t('zu selten')}
                            </StatusBadge>
                        </Tooltip>
                    ) : null}
                </div>
            ) : null}
            <Actions>
                <Switch
                    aria-label={t('Empfohlen: :tag', { tag: tag.name })}
                    data-testid={`featured-${tag.id}`}
                    checked={tag.featured}
                    onCheckedChange={(featured) => router.put(`${baseUrl}/${tag.id}/featured`, { featured }, options)}
                />
                {position > 0 ? (
                    <div className="flex items-center gap-1">
                        <Button
                            size="sm"
                            variant="ghost"
                            icon={ChevronUpIcon}
                            id={`move-up-${tag.id}`}
                            aria-label={t('Nach oben: :tag', { tag: tag.name })}
                            disabled={position === 1}
                            data-testid={`move-up-${tag.id}`}
                            onClick={() => move(position - 2)}
                        />
                        <Button
                            size="sm"
                            variant="ghost"
                            icon={ChevronDownIcon}
                            id={`move-down-${tag.id}`}
                            aria-label={t('Nach unten: :tag', { tag: tag.name })}
                            disabled={position === total}
                            data-testid={`move-down-${tag.id}`}
                            onClick={() => move(position)}
                        />
                    </div>
                ) : null}
                <Button size="sm" variant="ghost" data-testid={`edit-${tag.id}`} onClick={onEdit}>
                    {t('Bearbeiten')}
                </Button>
            </Actions>
        </Row>
    );
}

/**
 * The editor's first values, as `edit()` filled them: the stored name of every locale and the stored description of
 * the edited language, for a suggestion as for an approved tag, so a save never blanks what it did not show.
 */
export function editorFields(
    tag: Pick<ModerationPendingRow, 'icon' | 'names' | 'descriptions'>,
    editLocale: string,
    locales: string[],
    icons: string[],
) {
    return {
        icon: icons.includes(tag.icon) ? tag.icon : 'tag',
        description: tag.descriptions[editLocale] ?? '',
        names: Object.fromEntries(locales.map((locale) => [locale, tag.names[locale] ?? ''])),
    };
}

export function TagEditor({
    tag,
    url,
    editLocale,
    onEditLocaleChange,
    locales,
    languages,
    icons,
    onClose,
}: {
    tag: ModerationPendingRow | ModerationVocabularyRow;
    url: string;
    editLocale: string;
    onEditLocaleChange: (locale: string) => void;
    locales: string[];
    languages: ModerationLanguage[];
    icons: string[];
    onClose: () => void;
}) {
    const { t } = useTranslator();
    const form = useForm(editorFields(tag, editLocale, locales, icons));
    const { data, setData, errors, processing } = form;
    const missing = locales.filter((locale) => (data.names[locale] ?? '').trim() === '');
    const fieldError = (key: string) => (errors as Record<string, string | undefined>)[key];

    return (
        <form
            className="flex flex-col gap-4"
            onSubmit={(submit) => {
                submit.preventDefault();
                form.transform((fields) => ({ ...fields, locale: editLocale }));
                form.put(url, { preserveScroll: true, onSuccess: onClose });
            }}
        >
            {'copiedNames' in tag && tag.copiedNames ? (
                <Callout variant="warning" data-testid={`copied-names-${tag.id}`}>
                    {t(
                        'Alle Sprachen tragen denselben Namen — vermutlich vom alten Picker kopiert. Lösche die Sprachen, in denen er nicht steht.',
                    )}
                </Callout>
            ) : null}
            <Text className="text-sm">{t('Leer lassen heißt: in dieser Sprache nicht vorhanden.')}</Text>
            {missing.length > 0 ? (
                <Text className="text-sm" data-testid="missing-name-locales">
                    {t('Fehlt in: :langs', { langs: missing.join(', ').toUpperCase() })}
                </Text>
            ) : null}
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                {locales.map((locale) => (
                    <Input
                        key={locale}
                        label={t('Name (:lang)', { lang: locale.toUpperCase() })}
                        data-testid={`name-input-${locale}`}
                        value={data.names[locale] ?? ''}
                        onChange={(change) => setData('names', { ...data.names, [locale]: change.target.value })}
                        error={fieldError(`names.${locale}`)}
                    />
                ))}
            </div>
            {fieldError('names') ? <Text className="text-sm text-danger">{fieldError('names')}</Text> : null}
            <Select
                label={t('Symbol')}
                placeholder={t('Symbol wählen')}
                descriptionTrailing={t('Der Name steht neben dem Symbol — 52 Symbole, die verbreiteten zuerst.')}
                data-testid="icon-select"
                value={data.icon}
                onValueChange={(value) => setData('icon', value)}
                error={errors.icon}
            >
                {icons.map((icon) => (
                    <option key={icon} value={icon}>
                        {icon}
                    </option>
                ))}
            </Select>
            {/* The switch reloads the stored description of the chosen language, as `updatedEditLocale` did. */}
            <div
                className="flex flex-wrap gap-1"
                role="group"
                aria-label={t('Sprache der Beschreibung')}
                data-testid="description-locale-switch"
            >
                {languages.map((language) => (
                    <button
                        key={language.code}
                        type="button"
                        title={language.name}
                        aria-pressed={editLocale === language.code}
                        data-testid={`locale-button-${language.code}`}
                        onClick={() => {
                            onEditLocaleChange(language.code);
                            setData('description', tag.descriptions[language.code] ?? '');
                        }}
                        className={cx(
                            'flex items-center gap-1.5 rounded-md border px-2 py-1.5 text-xs transition-colors',
                            editLocale === language.code
                                ? 'border-accent-content bg-accent-soft text-ink'
                                : 'border-line text-ink-muted hover:bg-surface-sunken',
                        )}
                    >
                        {language.flag ? (
                            <img
                                src={language.flag}
                                alt=""
                                aria-hidden="true"
                                className="inline h-3 w-[18px] rounded-[2px] object-cover ring-1 ring-black/10 dark:ring-white/20"
                            />
                        ) : null}
                        <span>{language.code.toUpperCase()}</span>
                    </button>
                ))}
            </div>
            <Textarea
                label={t('Beschreibung (:lang)', { lang: editLocale.toUpperCase() })}
                descriptionTrailing={t('Gespeichert wird nur diese Sprache; die anderen acht bleiben unverändert.')}
                data-testid="description-input"
                rows={3}
                value={data.description}
                onChange={(change) => setData('description', change.target.value)}
                error={errors.description}
            />
            <div className="flex justify-end gap-2">
                <Button type="button" variant="ghost" data-testid="edit-cancel" onClick={onClose}>
                    {t('Abbrechen')}
                </Button>
                <Button type="submit" variant="primary" data-testid="edit-save" disabled={processing}>
                    {t('Speichern')}
                </Button>
            </div>
        </form>
    );
}

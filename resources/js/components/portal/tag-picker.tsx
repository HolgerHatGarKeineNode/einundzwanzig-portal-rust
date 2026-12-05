import { Combobox as BaseCombobox } from '@base-ui/react/combobox';
import { Field } from '@fluxui-dev/react';
import { CheckIcon, HandRaisedIcon, PlusIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import { useHttp } from '@inertiajs/react';
import { useState } from 'react';

import { controlClasses, emptyClasses, inputClasses, optionClasses, popupClasses } from '@/components/flux-gaps/styles';
import { StatusBadge } from '@/components/portal/status-badge';
import { cx } from '@/lib/cx';
import { type Translate, useTranslator } from '@/lib/translation';

/** One selectable tag, as the old `tags.picker` listed it. */
export type TagPickerOption = {
    id: number;
    name: string;
    featured: boolean;
    /** Unapproved while the approval gate is on: shown as "in Prüfung". */
    pending: boolean;
    /** The locale the name comes from when the reader's own has none ("nur auf DE vorhanden"). */
    substitutedLocale: string | null;
    /** Every locale's name and slug, so a search in any language finds the tag. */
    aliases: string[];
    /** The reader's description, or the nearest locale's; empty when the tag has none at all. */
    description: string;
    /** The locale the description comes from when the reader's own has none. */
    descriptionSubstitutedLocale: string | null;
    /** A promise to visitors (issue #149), such as "Familien". */
    commitment: boolean;
    /** The `tag_groups` the tag belongs to, by its German name. */
    groups: string[];
    /** The Families tag, whose promise the event text has to keep. */
    familyHint: boolean;
};

/** The groups with their own phrasing, in the order the PHP config lists them. */
const GROUP_ORDER = ['format', 'niveau'];

/**
 * The soft contradiction hints of issue #149: every group the selection holds two or more members of, with the
 * selected names in option order. A group without its own phrasing gets the generic one rather than silence.
 */
export function groupConflicts(selected: TagPickerOption[], t: Translate): { group: string; message: string }[] {
    const rank = (group: string) => (GROUP_ORDER.includes(group) ? GROUP_ORDER.indexOf(group) : GROUP_ORDER.length);
    const groups = [...new Set(selected.flatMap((option) => option.groups))].sort((a, b) => rank(a) - rank(b));

    return groups.flatMap((group) => {
        const members = selected.filter((option) => option.groups.includes(group));
        if (members.length < 2) return [];
        const names = members.map((option) => option.name).join(' + ');
        const message =
            group === 'format'
                ? t(
                      '„:names“ gleichzeitig? Das passt nur, wenn das Programm beides bewusst anbietet — prüfe die Format-Tags.',
                      { names },
                  )
                : group === 'niveau'
                  ? t(
                        '„:names“ gleichzeitig? Wähle eine Zielgruppen-Stufe oder beschreibe getrennte Programmteile im Eventtext.',
                        { names },
                    )
                  : t('„:names“ gleichzeitig gewählt — prüfe, ob das beabsichtigt ist.', { names });

        return [{ group, message }];
    });
}

/** The read-only mark of a promise to visitors, the same in the picker and on the moderation screen. */
export function CommitmentBadge({ testId, className }: { testId: string; className?: string }) {
    const { t } = useTranslator();

    return (
        <StatusBadge size="sm" tone="neutral" icon={HandRaisedIcon} data-testid={testId} className={className}>
            {t('Versprechen an Besucher')}
        </StatusBadge>
    );
}

const fold = (text: string) =>
    text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();

/**
 * The old `tags.picker`: a multi-select of tags with a row that creates the typed tag, or suggests it while the
 * approval gate is on. At rest only featured tags show; typing searches every tag in every language.
 */
export function TagPicker({
    options: initial,
    value,
    onChange,
    type,
    createUrl,
    canCreateDirectly,
    required = false,
    label,
    error,
}: {
    options: TagPickerOption[];
    value: number[];
    onChange: (ids: number[]) => void;
    type: string;
    /** Null for guests: the create row is not offered. */
    createUrl: string | null;
    canCreateDirectly: boolean;
    required?: boolean;
    label?: string;
    error?: string;
}) {
    const { t } = useTranslator();
    label ??= t('Tags');
    const [options, setOptions] = useState(initial);
    const [query, setQuery] = useState('');
    const http = useHttp<{ name: string; type: string }, TagPickerOption | null>({ name: '', type });
    const typed = query.trim().replace(/\s+/gu, ' ');
    const selected = options.filter((option) => value.includes(option.id));
    const explained = selected.filter((option) => option.description !== '');
    const exact = options.some((option) => [option.name, ...option.aliases].some((name) => fold(name) === fold(typed)));

    const create = () => {
        if (!createUrl || typed.length < 2 || http.processing) return;
        http.transform(() => ({ name: typed, type }));
        void http.post(createUrl).then((tag) => {
            if (!tag) return;
            setOptions((current) => (current.some((option) => option.id === tag.id) ? current : [...current, tag]));
            if (!value.includes(tag.id)) onChange([...value, tag.id]);
            setQuery('');
        });
    };

    return (
        <Field>
            <Field.Label badge={required ? t('Pflicht') : undefined}>{label}</Field.Label>
            <BaseCombobox.Root<TagPickerOption, true>
                multiple
                items={options}
                value={selected}
                onValueChange={(picked, details) => {
                    if (details.reason === 'escape-key') return details.cancel();
                    onChange(picked.map((option) => option.id));
                }}
                inputValue={query}
                onInputValueChange={setQuery}
                filter={(option, search) => {
                    const needle = fold(search.trim());
                    if (needle === '') return option.featured;
                    return [option.name, ...option.aliases, option.description].some((name) =>
                        fold(name).includes(needle),
                    );
                }}
                itemToStringLabel={(option) => option.name}
                itemToStringValue={(option) => String(option.id)}
            >
                <BaseCombobox.InputGroup
                    data-testid="tag-picker"
                    className={cx(controlClasses, 'flex min-h-10 cursor-text px-2 py-1.5')}
                >
                    <BaseCombobox.Chips
                        className="flex w-full flex-wrap items-center gap-1"
                        aria-label={selected.length > 0 ? t('Selected') : undefined}
                    >
                        {selected.map((option) => (
                            <BaseCombobox.Chip
                                key={option.id}
                                aria-label={option.name}
                                className="flex items-center gap-1 rounded-md bg-zinc-800/5 py-0.5 ps-2 pe-0.5 text-sm font-medium text-ink outline-none focus-visible:outline-2 focus-visible:outline-accent-content dark:bg-white/15"
                            >
                                {option.name}
                                <BaseCombobox.ChipRemove
                                    aria-label={t('Remove :name', { name: option.name })}
                                    className="flex size-6 items-center justify-center rounded text-ink-muted hover:text-ink"
                                >
                                    <XMarkIcon variant="micro" />
                                </BaseCombobox.ChipRemove>
                            </BaseCombobox.Chip>
                        ))}
                        <BaseCombobox.Input
                            placeholder={selected.length > 0 ? undefined : t('Tags wählen')}
                            className={cx(inputClasses, 'h-7 min-w-24 ps-1')}
                            onKeyDown={(key) => {
                                if (key.key === 'Enter' && typed.length >= 2 && !exact && createUrl) {
                                    key.preventDefault();
                                    create();
                                }
                            }}
                        />
                    </BaseCombobox.Chips>
                </BaseCombobox.InputGroup>
                <BaseCombobox.Portal>
                    <BaseCombobox.Positioner sideOffset={4} className="z-50">
                        <BaseCombobox.Popup className={cx(popupClasses, 'w-(--anchor-width)')}>
                            <BaseCombobox.Empty className={emptyClasses}>{t('Keine Treffer.')}</BaseCombobox.Empty>
                            <BaseCombobox.List>
                                {(option: TagPickerOption) => (
                                    <BaseCombobox.Item
                                        key={option.id}
                                        value={option}
                                        data-testid={`tag-option-${option.id}`}
                                        data-featured={option.featured ? 'true' : 'false'}
                                        className={cx(optionClasses, 'items-start')}
                                    >
                                        <span className="flex size-4 shrink-0 items-center self-center">
                                            <BaseCombobox.ItemIndicator>
                                                <CheckIcon variant="micro" />
                                            </BaseCombobox.ItemIndicator>
                                        </span>
                                        {/* The dot stays beside the name's first line; name, badges and description share one text column. */}
                                        <span className="flex min-w-0 flex-1 items-start gap-2">
                                            <span
                                                aria-hidden="true"
                                                className="shrink-0 text-xs leading-5 text-ink-muted"
                                            >
                                                {option.featured ? '●' : '○'}
                                            </span>
                                            <span className="flex min-w-0 flex-1 flex-col">
                                                <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
                                                    <span className="min-w-0 wrap-anywhere">{option.name}</span>
                                                    {option.commitment ? (
                                                        <CommitmentBadge
                                                            testId={`commitment-badge-${option.id}`}
                                                            className="max-w-full whitespace-normal"
                                                        />
                                                    ) : null}
                                                    {option.pending ? (
                                                        <StatusBadge size="sm" tone="warn">
                                                            {t('in Prüfung')}
                                                        </StatusBadge>
                                                    ) : null}
                                                </span>
                                                {option.substitutedLocale ? (
                                                    <span className="flex items-center gap-1 text-xs text-ink-muted">
                                                        <span aria-hidden="true">└</span>
                                                        <span>
                                                            {t('nur auf :lang vorhanden', {
                                                                lang: option.substitutedLocale.toUpperCase(),
                                                            })}
                                                        </span>
                                                    </span>
                                                ) : null}
                                                {option.description !== '' ? (
                                                    <span className="line-clamp-2 text-xs text-ink-muted">
                                                        {option.description}
                                                    </span>
                                                ) : null}
                                            </span>
                                        </span>
                                    </BaseCombobox.Item>
                                )}
                            </BaseCombobox.List>
                            {createUrl && typed.length >= 2 && !exact ? (
                                <button
                                    type="button"
                                    data-testid="tag-create"
                                    disabled={http.processing}
                                    onClick={create}
                                    className={cx(optionClasses, 'w-full text-start hover:bg-zinc-800/5')}
                                >
                                    <PlusIcon variant="micro" />
                                    <span>
                                        {canCreateDirectly ? t('als neuen Tag anlegen:') : t('vorschlagen:')} „{typed}“
                                    </span>
                                </button>
                            ) : null}
                        </BaseCombobox.Popup>
                    </BaseCombobox.Positioner>
                </BaseCombobox.Portal>
            </BaseCombobox.Root>
            <Field.Description>
                {required
                    ? t('Mindestens 1 Tag — in diesem Land erforderlich.')
                    : t('Optional — hilft Besuchern, dein Event zu finden.')}
            </Field.Description>
            {explained.length > 0 ? (
                <dl className="flex flex-col gap-2" data-testid="tag-definitions">
                    {explained.map((option) => (
                        <div
                            key={option.id}
                            className="flex flex-col gap-0.5"
                            data-testid={`tag-definition-${option.id}`}
                        >
                            <dt className="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm font-medium text-ink">
                                {option.name}
                                {option.commitment ? (
                                    <CommitmentBadge testId={`definition-commitment-${option.id}`} />
                                ) : null}
                            </dt>
                            <dd className="text-xs leading-relaxed text-ink-muted">
                                {option.descriptionSubstitutedLocale ? (
                                    <>
                                        <span className="me-1" aria-hidden="true">
                                            └
                                        </span>
                                        {`${t('nur auf :lang vorhanden', { lang: option.descriptionSubstitutedLocale.toUpperCase() })}: `}
                                    </>
                                ) : null}
                                {option.description}
                            </dd>
                        </div>
                    ))}
                </dl>
            ) : null}
            <div aria-live="polite">
                {selected.some((option) => option.familyHint) ? (
                    <p className="flex items-start gap-1 text-xs text-ink-muted" data-testid="family-hint">
                        <span aria-hidden="true">└</span>
                        <span>
                            {t('Beschreibe im Eventtext, was für Kinder da ist — Spielplatz, Spielecke, Platz.')}
                        </span>
                    </p>
                ) : null}
                {groupConflicts(selected, t).map(({ group, message }) => (
                    <p
                        key={group}
                        className="flex items-start gap-1 text-xs text-ink-muted"
                        data-testid={`group-hint-${group}`}
                    >
                        <span aria-hidden="true">└</span>
                        <span>{message}</span>
                    </p>
                ))}
            </div>
            {error ? <Field.Error message={error} /> : null}
        </Field>
    );
}

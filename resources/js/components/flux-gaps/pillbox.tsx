import { Combobox as BaseCombobox } from '@base-ui/react/combobox';
import { Field } from '@fluxui-dev/react';
import { CheckIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';

import { Option, type OptionItem, optionsFrom } from './options';
import { controlClasses, emptyClasses, inputClasses, optionClasses, popupClasses } from './styles';

type PillboxProps = {
    label?: ReactNode;
    description?: ReactNode;
    placeholder?: string;
    name?: string;
    value?: string[];
    defaultValue?: string[];
    onValueChange?: (value: string[]) => void;
    empty?: ReactNode;
    className?: string;
    children: ReactNode;
};

/**
 * Multi-select with removable pills and a search input. Stands in for
 * `<flux:pillbox variant="combobox" multiple>` with `<flux:pillbox.option>`; options are `<Pillbox.Option>`.
 * Backspace at the start of the input removes the last pill, Left Arrow walks into the pills.
 */
function PillboxRoot({
    label,
    description,
    placeholder,
    name,
    value,
    defaultValue,
    onValueChange,
    empty,
    className,
    children,
}: PillboxProps) {
    const { t } = useTranslator();
    empty ??= t('Keine Treffer.');
    const items = optionsFrom(children);
    const pick = (values: string[] | undefined) =>
        values === undefined ? undefined : items.filter((item) => values.includes(item.value));

    return (
        <Field className={className}>
            {label ? <Field.Label>{label}</Field.Label> : null}
            {description ? <Field.Description>{description}</Field.Description> : null}
            <BaseCombobox.Root<OptionItem, true>
                multiple
                items={items}
                name={name}
                value={pick(value)}
                defaultValue={pick(defaultValue)}
                onValueChange={(selected, details) => {
                    // Base UI empties the whole selection on Escape once the list is closed: one key would throw
                    // away every pill. Pills are removed one by one (Backspace, the x) or not at all.
                    if (details.reason === 'escape-key') return details.cancel();
                    onValueChange?.(selected.map((item) => item.value));
                }}
                itemToStringLabel={(item) => item.label}
                itemToStringValue={(item) => item.value}
            >
                <BaseCombobox.InputGroup className={cx(controlClasses, 'flex min-h-10 cursor-text px-2 py-1.5')}>
                    <BaseCombobox.Value>
                        {(selected: OptionItem[]) => (
                            <BaseCombobox.Chips
                                className="flex w-full flex-wrap items-center gap-1"
                                aria-label={selected.length > 0 ? t('Selected') : undefined}
                            >
                                {selected.map((item) => (
                                    <BaseCombobox.Chip
                                        key={item.value}
                                        aria-label={item.label}
                                        className="flex items-center gap-1 rounded-md bg-zinc-800/5 py-0.5 ps-2 pe-0.5 text-sm font-medium text-ink outline-none focus-visible:outline-2 focus-visible:outline-accent-content dark:bg-white/15"
                                    >
                                        {item.label}
                                        <BaseCombobox.ChipRemove
                                            aria-label={t('Remove :name', { name: item.label })}
                                            className="flex size-6 items-center justify-center rounded text-ink-muted hover:text-ink"
                                        >
                                            <XMarkIcon variant="micro" />
                                        </BaseCombobox.ChipRemove>
                                    </BaseCombobox.Chip>
                                ))}
                                <BaseCombobox.Input
                                    placeholder={selected.length > 0 ? undefined : placeholder}
                                    className={cx(inputClasses, 'h-7 min-w-24 ps-1')}
                                />
                            </BaseCombobox.Chips>
                        )}
                    </BaseCombobox.Value>
                </BaseCombobox.InputGroup>
                <BaseCombobox.Portal>
                    <BaseCombobox.Positioner sideOffset={4} className="z-50">
                        <BaseCombobox.Popup className={cx(popupClasses, 'w-(--anchor-width)')}>
                            <BaseCombobox.Empty className={emptyClasses}>{empty}</BaseCombobox.Empty>
                            <BaseCombobox.List>
                                {(item: OptionItem) => (
                                    <BaseCombobox.Item key={item.value} value={item} className={optionClasses}>
                                        <span className="flex size-4 shrink-0 items-center">
                                            <BaseCombobox.ItemIndicator>
                                                <CheckIcon variant="micro" />
                                            </BaseCombobox.ItemIndicator>
                                        </span>
                                        {item.label}
                                    </BaseCombobox.Item>
                                )}
                            </BaseCombobox.List>
                        </BaseCombobox.Popup>
                    </BaseCombobox.Positioner>
                </BaseCombobox.Portal>
            </BaseCombobox.Root>
        </Field>
    );
}

export const Pillbox = Object.assign(PillboxRoot, { Option });

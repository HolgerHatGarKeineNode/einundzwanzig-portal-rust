import { Combobox as BaseCombobox } from '@base-ui/react/combobox';
import { Field } from '@fluxui-dev/react';
import { CheckIcon, ChevronUpDownIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import type { ReactNode } from 'react';

import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';

import { Option, type OptionItem, optionsFrom } from './options';
import {
    controlClasses,
    emptyClasses,
    iconButtonClasses,
    inputClasses,
    optionClasses,
    popupClasses,
    triggerClasses,
} from './styles';

type ComboboxProps = {
    label?: ReactNode;
    description?: ReactNode;
    placeholder?: string;
    name?: string;
    required?: boolean;
    value?: string | null;
    defaultValue?: string | null;
    onValueChange?: (value: string | null) => void;
    empty?: ReactNode;
    className?: string;
    /** Names the input when there is no visible label, such as in a toolbar; names the button when `trigger` is set. */
    'aria-label'?: string;
    /**
     * Renders the closed combobox as a button with this content instead of an input, and moves the search into the
     * popup, like `<flux:select variant="listbox" searchable>` with a custom `button` slot. There is no clear button:
     * a value picked this way is always set.
     */
    trigger?: ReactNode;
    children: ReactNode;
};

/**
 * Searchable single select. Stands in for `<flux:select variant="listbox" searchable>` and
 * `<flux:select variant="combobox">`, which Flux React does not ship yet; options are written as
 * `<Combobox.Option value="…">`, so moving to Flux means renaming the tags.
 */
function ComboboxRoot({
    label,
    description,
    placeholder,
    name,
    required,
    value,
    defaultValue,
    onValueChange,
    empty,
    className,
    'aria-label': ariaLabel,
    trigger,
    children,
}: ComboboxProps) {
    const { t } = useTranslator();
    empty ??= t('Keine Treffer.');
    const items = optionsFrom(children);
    const find = (v: string | null | undefined) => (v == null ? v : (items.find((item) => item.value === v) ?? null));

    return (
        <Field className={className}>
            {label ? <Field.Label>{label}</Field.Label> : null}
            {description ? <Field.Description>{description}</Field.Description> : null}
            <BaseCombobox.Root<OptionItem>
                items={items}
                name={name}
                required={required}
                value={find(value)}
                defaultValue={find(defaultValue)}
                onValueChange={(item, details) => {
                    // Base UI clears the value on Escape once the list is closed; Flux does not, and the clear
                    // button already does that on purpose.
                    if (details.reason === 'escape-key') return details.cancel();
                    onValueChange?.(item?.value ?? null);
                }}
                onInputValueChange={(_text, details) => {
                    if (details.reason === 'escape-key') details.cancel();
                }}
                itemToStringLabel={(item) => item.label}
                itemToStringValue={(item) => item.value}
            >
                {trigger ? (
                    <BaseCombobox.Trigger aria-label={ariaLabel} className={triggerClasses}>
                        {trigger}
                        <ChevronUpDownIcon variant="micro" aria-hidden className="shrink-0 text-ink-subtle" />
                    </BaseCombobox.Trigger>
                ) : (
                    <BaseCombobox.InputGroup className={cx(controlClasses, 'flex h-10 items-center gap-1 ps-3 pe-2')}>
                        <BaseCombobox.Input placeholder={placeholder} aria-label={ariaLabel} className={inputClasses} />
                        <BaseCombobox.Clear className={iconButtonClasses} aria-label={t('Clear selection')}>
                            <XMarkIcon variant="micro" />
                        </BaseCombobox.Clear>
                        <BaseCombobox.Trigger className={iconButtonClasses} aria-label={t('Open list')}>
                            <ChevronUpDownIcon variant="micro" />
                        </BaseCombobox.Trigger>
                    </BaseCombobox.InputGroup>
                )}
                <BaseCombobox.Portal>
                    <BaseCombobox.Positioner sideOffset={4} align={trigger ? 'end' : undefined} className="z-50">
                        <BaseCombobox.Popup
                            className={cx(
                                popupClasses,
                                trigger ? 'w-64 max-w-(--available-width)' : 'w-(--anchor-width)',
                            )}
                        >
                            {trigger ? (
                                // Pinned while the list scrolls under it; the popup's own surface keeps the list out of view.
                                <div className="sticky top-0 z-10 -mt-[.3125rem] bg-white pt-[.3125rem] pb-1 dark:bg-zinc-700">
                                    <div className={cx(controlClasses, 'flex h-10 items-center ps-3 pe-2')}>
                                        <BaseCombobox.Input
                                            placeholder={placeholder}
                                            aria-label={placeholder}
                                            className={inputClasses}
                                        />
                                    </div>
                                </div>
                            ) : null}
                            <BaseCombobox.Empty className={emptyClasses}>{empty}</BaseCombobox.Empty>
                            <BaseCombobox.List>
                                {(item: OptionItem) => (
                                    <BaseCombobox.Item key={item.value} value={item} className={optionClasses}>
                                        <span className="flex size-4 shrink-0 items-center">
                                            <BaseCombobox.ItemIndicator>
                                                <CheckIcon variant="micro" />
                                            </BaseCombobox.ItemIndicator>
                                        </span>
                                        {item.content}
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

export const Combobox = Object.assign(ComboboxRoot, { Option });

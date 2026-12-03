import { Children, isValidElement, type ReactNode } from 'react';

/** `label` is the text a search matches and the input shows; `content` is what the list renders. */
export type OptionItem = { value: string; label: string; content: ReactNode };

export type OptionProps = { value: string; children: ReactNode };

/**
 * Written like `<flux:select.option value="…">Label</flux:select.option>`. It renders nothing by itself: the
 * combobox and pillbox read their options from these children, so the markup stays the Flux markup.
 */
export function Option(_props: OptionProps): ReactNode {
    return null;
}

function textOf(node: ReactNode): string {
    if (typeof node === 'string' || typeof node === 'number') return String(node);
    if (Array.isArray(node)) return node.map(textOf).join('');
    if (isValidElement<{ children?: ReactNode }>(node)) return textOf(node.props.children);
    return '';
}

export function optionsFrom(children: ReactNode): OptionItem[] {
    return Children.toArray(children)
        .filter((child) => isValidElement<OptionProps>(child) && child.type === Option)
        .map((child) => {
            const { value, children: label } = (child as React.ReactElement<OptionProps>).props;
            return { value, label: textOf(label), content: label };
        });
}

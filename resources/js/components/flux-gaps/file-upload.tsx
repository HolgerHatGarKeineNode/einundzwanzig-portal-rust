import { CloudArrowUpIcon, DocumentIcon, XMarkIcon } from '@fluxui-dev/react/icons';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';

import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';

import { iconButtonClasses } from './styles';

type FileUploadProps = {
    label: ReactNode;
    description?: ReactNode;
    name?: string;
    accept?: string;
    multiple?: boolean;
    onChange?: (files: File[]) => void;
    heading?: ReactNode;
    text?: ReactNode;
    className?: string;
};

/**
 * Drop zone with preview. Stands in for `<flux:file-upload>` with `<flux:file-upload.dropzone heading text>` and
 * the `<flux:file-item>` list below it. The control is a real `<input type="file">`: it takes focus, Enter or
 * Space opens the system picker, and a form submits the chosen files, also after a drop or a removal.
 */
export function FileUpload({
    label,
    description,
    name,
    accept,
    multiple = false,
    onChange,
    heading,
    text,
    className,
}: FileUploadProps) {
    const { t } = useTranslator();
    heading ??= t('Drag a file here or choose one');
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const [files, setFiles] = useState<File[]>([]);
    const [dragging, setDragging] = useState(false);

    function choose(next: File[]) {
        const kept = multiple ? next : next.slice(0, 1);
        if (input.current) {
            const transfer = new DataTransfer();
            kept.forEach((file) => transfer.items.add(file));
            input.current.files = transfer.files;
        }
        setFiles(kept);
        onChange?.(kept);
    }

    return (
        <div className={cx('flex flex-col gap-2', className)}>
            <label htmlFor={id} className="text-sm font-medium text-ink">
                {label}
            </label>
            {description ? (
                <p id={`${id}-description`} className="text-sm text-ink-muted">
                    {description}
                </p>
            ) : null}
            <label
                htmlFor={id}
                onDragOver={(event) => {
                    event.preventDefault();
                    setDragging(true);
                }}
                onDragLeave={() => setDragging(false)}
                onDrop={(event) => {
                    event.preventDefault();
                    setDragging(false);
                    choose([...(multiple ? files : []), ...Array.from(event.dataTransfer.files)]);
                }}
                data-dragging={dragging ? '' : undefined}
                className={cx(
                    'flex cursor-pointer flex-col items-center gap-1 rounded-lg border border-dashed border-line-control p-6 text-center',
                    'bg-white hover:bg-zinc-50 data-dragging:border-accent-content data-dragging:bg-accent/10',
                    'dark:bg-white/10 dark:hover:bg-white/15',
                    'has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent-content',
                )}
            >
                <CloudArrowUpIcon className="size-6 text-ink-muted" />
                <span className="text-sm font-medium text-ink">{heading}</span>
                {text ? <span className="text-sm text-ink-muted">{text}</span> : null}
                <input
                    ref={input}
                    id={id}
                    type="file"
                    name={name}
                    accept={accept}
                    multiple={multiple}
                    aria-describedby={description ? `${id}-description` : undefined}
                    className="sr-only"
                    onChange={(event) =>
                        choose([...(multiple ? files : []), ...Array.from(event.currentTarget.files ?? [])])
                    }
                />
            </label>
            {files.length > 0 ? (
                <ul className="flex flex-col gap-2" aria-label={t('Selected files')}>
                    {files.map((file, index) => (
                        <FileItem
                            key={`${file.name}-${file.size}-${index}`}
                            file={file}
                            onRemove={() => {
                                choose(files.filter((_, i) => i !== index));
                                input.current?.focus();
                            }}
                        />
                    ))}
                </ul>
            ) : null}
        </div>
    );
}

const bytes = new Intl.NumberFormat('de-DE', { style: 'unit', unit: 'byte', unitDisplay: 'long' });
const kilobytes = new Intl.NumberFormat('de-DE', { style: 'unit', unit: 'kilobyte', maximumFractionDigits: 0 });
const megabytes = new Intl.NumberFormat('de-DE', { style: 'unit', unit: 'megabyte', maximumFractionDigits: 1 });

function formatSize(size: number): string {
    if (size < 1000) return bytes.format(size);
    return size < 1_000_000 ? kilobytes.format(size / 1000) : megabytes.format(size / 1_000_000);
}

/** Stand-in for `<flux:file-item>`: thumbnail for images, name, size, remove button. */
export function FileItem({ file, onRemove }: { file: File; onRemove?: () => void }) {
    const { t } = useTranslator();
    const preview = usePreview(file);

    return (
        <li className="flex items-center gap-3 rounded-lg border border-line p-2">
            {preview ? (
                <img src={preview} alt="" className="size-10 shrink-0 rounded-md object-cover" />
            ) : (
                <span className="flex size-10 shrink-0 items-center justify-center rounded-md bg-surface-sunken">
                    <DocumentIcon variant="mini" className="text-ink-muted" />
                </span>
            )}
            <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate text-sm font-medium text-ink">{file.name}</span>
                <span className="font-mono text-sm text-ink-muted">{formatSize(file.size)}</span>
            </span>
            {onRemove ? (
                <button
                    type="button"
                    onClick={onRemove}
                    aria-label={t('Remove :name', { name: file.name })}
                    className={cx(iconButtonClasses, 'size-11')}
                >
                    <XMarkIcon variant="mini" />
                </button>
            ) : null}
        </li>
    );
}

function usePreview(file: File): string | null {
    const [url, setUrl] = useState<string | null>(null);

    useEffect(() => {
        if (!file.type.startsWith('image/')) return;
        const objectUrl = URL.createObjectURL(file);
        setUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [file]);

    return url;
}

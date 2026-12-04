/**
 * The old `<flux:chart>` sparkline: one line over the points, no axes, scaled to its box. The line takes the current
 * text colour, so the caller sets its ink (the dashboard draws it in `ink-muted`; orange is kept for what can be clicked).
 */
export function Sparkline({ points, label, className }: { points: number[]; label: string; className?: string }) {
    const max = Math.max(...points, 1);
    const step = points.length > 1 ? 100 / (points.length - 1) : 0;
    const path = points.map((point, index) => `${index * step},${30 - (point / max) * 28 - 1}`).join(' ');

    return (
        <svg
            viewBox="0 0 100 30"
            preserveAspectRatio="none"
            role="img"
            aria-label={label}
            className={className ?? 'h-8 w-24 shrink-0'}
        >
            <polyline
                points={path}
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                vectorEffect="non-scaling-stroke"
            />
        </svg>
    );
}

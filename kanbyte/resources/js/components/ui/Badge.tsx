import type { ReactNode } from 'react';

// The Badge primitive (establish-design-system-and-ui-consistency D1): the
// source/status badge (rounded, uppercase, tiny) — the de facto badge language
// tokenized. Tones (the established badge taxonomy, both themes):
//   success — the active/file tier (emerald soft; the badge's success tint)
//   neutral — env / literal
//   muted   — default / disabled / unset
//   warning — secret
// The soft tints are the established palette treatments (standard Tailwind
// colours with explicit light + dark pairs — not one-off hex); the five-role
// token system governs the action surfaces.

export type BadgeTone = 'success' | 'neutral' | 'muted' | 'warning';

// inline-flex + gap: the badge carries an optional leading icon (the board's
// stall badge) — text-only badges render identically.
const BASE = 'inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide';

const TONES: Record<BadgeTone, string> = {
    success: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-900 dark:text-emerald-200',
    neutral: 'bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300',
    muted: 'bg-zinc-100 text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400',
    warning: 'bg-amber-100 text-amber-800 dark:bg-amber-900 dark:text-amber-200',
};

interface Props {
    tone?: BadgeTone;
    title?: string;
    testId?: string;
    className?: string;
    children: ReactNode;
}

export function Badge({ tone = 'neutral', title, testId, className = '', children }: Props) {
    return (
        <span className={`${BASE} ${TONES[tone]} ${className}`} title={title} data-testid={testId}>
            {children}
        </span>
    );
}

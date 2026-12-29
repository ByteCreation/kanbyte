import type { ReactNode } from 'react';

// The Badge primitive (establish-design-system-and-ui-consistency D1): the
// source/status badge (rounded, uppercase, tiny) — the de facto badge language
// tokenized. Tones (the established badge taxonomy, both themes):
//   success — the active/file tier (the SUCCESS token tint family)
//   neutral — env / literal
//   muted   — default / disabled / unset
//   warning — secret (the WARNING token tint family)
// Token conformance (remediate-design-consistency-audit finding 2): the
// success/warning tones ride the SUCCESS/WARNING token tint families
// (`bg-success-soft` + `text-success-text` / `bg-warning-soft` +
// `text-warning-text` — explicit per theme through the tokens, no `dark:`
// pairs). This SUPERSEDES the recorded D1 split ("the soft tints are the
// established palette treatments — standard Tailwind colours with explicit
// light + dark pairs; the five-role token system governs the ACTION surfaces"):
// that split IS the inconsistency this remediation removes (the EMERALD success
// tone beside the system's GREEN success role — two greens in one product; the
// raw-amber + `dark:`-pair mechanism the token block exists to eliminate).
// The neutral/muted tones stay the PRESERVED zinc neutral base; the taxonomy
// (tones, BASE treatment, every testid) is UNCHANGED — only the success/
// warning TINTS move onto the token families.

export type BadgeTone = 'success' | 'neutral' | 'muted' | 'warning';

// inline-flex + gap: the badge carries an optional leading icon (the board's
// stall badge) — text-only badges render identically.
const BASE = 'inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide';

const TONES: Record<BadgeTone, string> = {
    success: 'bg-success-soft text-success-text',
    neutral: 'bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300',
    muted: 'bg-zinc-100 text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400',
    warning: 'bg-warning-soft text-warning-text',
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

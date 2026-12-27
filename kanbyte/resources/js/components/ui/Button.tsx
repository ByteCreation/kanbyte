import type { ButtonHTMLAttributes, ReactNode } from 'react';

// The Button primitive (establish-design-system-and-ui-consistency D1): the
// ONE presentational button every page + component adopts — the ad-hoc
// className strings consolidate here. PRESENTATIONAL (no endpoint logic): the
// behavioural wrappers (ActionButton, the dialogs) keep their behaviour and
// render through this primitive.
//
// Variants (the semantic colour system, D2 — every colour is a token):
//   primary    — save/CTA (blue; H4 the primary-action convention)
//   secondary  — neutral outline (Cancel and friends)
//   destructive — solid red fill: the CONFIRMED destructive act (D3)
//   success    — green outline: go/advance (PRESERVED semantics)
//   ghost      — text/icon, no border; with `danger` it is the destructive
//                TRIGGER treatment (red text/ghost — D3's one red scale:
//                solid for confirms, red text/ghost for triggers)
//
// Sizes sm/md; icon mode renders a square icon button (the accessible name
// is required — pass aria-label). Pending (in-flight) state: disabled +
// aria-busy + the pending label (the ActionButton pattern — H1 visibility of
// system status). The focus ring is the system ring (task 1.3: the sticky
// save bar's treatment).

export type ButtonVariant = 'primary' | 'secondary' | 'destructive' | 'success' | 'ghost';
export type ButtonSize = 'sm' | 'md';
export type ButtonAlign = 'center' | 'start';

/** The system focus-visible ring (task 1.3 — the sticky save bar's treatment
 *  becomes the system-wide focus standard). */
export const FOCUS_RING =
    'focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-500';

const BASE = `inline-flex items-center gap-1.5 rounded font-medium transition-colors disabled:opacity-50 ${FOCUS_RING}`;

/** Label alignment: centered like every button by default; `start` left-aligns
 *  full-width menu rows (the TodoRow popup's choice buttons) — a prop, not a
 *  className override, so the two justify utilities never collide. */
const ALIGNMENTS: Record<ButtonAlign, string> = {
    center: 'justify-center',
    start: 'justify-start text-left',
};

const SIZES: Record<ButtonSize, string> = {
    sm: 'px-2 py-1 text-xs',
    md: 'px-3 py-1.5 text-sm',
};

/** Icon mode: a square button (the board header's h-7 w-7 / the card footer's
 *  h-6 w-6 icon vocabulary — one geometry per size). */
const ICON_SIZES: Record<ButtonSize, string> = {
    sm: 'h-6 w-6 p-1',
    md: 'h-7 w-7 p-1.5',
};

const VARIANTS: Record<ButtonVariant, string> = {
    primary: 'bg-primary text-white hover:bg-primary-hover',
    secondary:
        'border border-zinc-300 text-zinc-700 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800',
    destructive: 'bg-danger text-white hover:bg-danger-hover',
    success: 'border border-success text-success-text hover:bg-success-soft',
    ghost: 'text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800',
};

/** The danger tint (D3's trigger treatment): replaces the variant's colour
 *  classes with the danger text/soft scale — one red family for triggers. */
const DANGER_GHOST = 'text-danger-text hover:bg-danger-soft';

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'type'> {
    variant?: ButtonVariant;
    size?: ButtonSize;
    /** Icon mode: the icon node; the button renders square (pass aria-label —
     *  the accessible name is required in icon mode). */
    icon?: ReactNode;
    /** Label alignment: `center` (default) or `start` for full-width menu
     *  rows (the TodoRow popup's choice buttons). */
    align?: ButtonAlign;
    /** In-flight: disabled + aria-busy + the pending label (H1). */
    pending?: boolean;
    /** What the button reads while pending (falls back to the label). */
    pendingLabel?: string;
    /** The destructive TRIGGER tint (ghost/secondary): red text + soft hover. */
    danger?: boolean;
    /** Defaults to "button" (the form-submit override stays explicit). */
    type?: 'button' | 'submit' | 'reset';
    /** data-* attributes pass through (the pinned test-ids). */
    [key: `data-${string}`]: string | undefined;
}

export function Button({
    variant = 'secondary',
    size = 'md',
    icon,
    align = 'center',
    pending = false,
    pendingLabel,
    danger = false,
    type = 'button',
    className = '',
    children,
    disabled,
    ...rest
}: Props) {
    const iconMode = icon !== undefined;
    const sizeClass = iconMode ? ICON_SIZES[size] : SIZES[size];
    const variantClass = danger && (variant === 'ghost' || variant === 'secondary') ? DANGER_GHOST : VARIANTS[variant];
    const label = pending && pendingLabel !== undefined ? pendingLabel : children;

    return (
        <button
            type={type}
            disabled={disabled || pending}
            aria-busy={pending || undefined}
            className={`${BASE} ${sizeClass} ${variantClass} ${ALIGNMENTS[align]} ${className}`}
            {...rest}
        >
            {iconMode ? icon : label}
        </button>
    );
}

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
//                TRIGGER tint (red text/ghost — D3's one red scale). The
//                BUTTON-SHAPED labelled destructive trigger (ConfirmPopup's
//                triggerLabel mode) layers a ConfirmPopup-LOCAL
//                `border border-danger-border` on top — DANGER_GHOST itself
//                stays borderless (the icon-mode red-X + plain ghosts).
//
// Sizes sm/md; icon mode renders a square icon button (the accessible name
// is required — pass aria-label). Pending (in-flight) state: disabled +
// aria-busy + the pending label (the ActionButton pattern — H1 visibility of
// system status). The focus ring is the system ring (task 1.3: the sticky
// save bar's treatment).
//
// DISABLED treatment (D9 — the owner's dark-mode report: the disabled Save
// "reads as near-absent" on the dark bar): disabled buttons NEVER blend with
// transparency. The saturated SOLID-fill variants (primary, destructive)
// carry a dedicated muted-fill token at FULL opacity per theme (light:
// *-300 fill + *-900 text; dark: a muted mid-tone fill + white text) — the
// muted fill still signals "disabled" (H1 + H6) while staying clearly
// present against the bar in BOTH themes. The neutral OUTLINE/ghost variants
// keep the `disabled:opacity-50` dim: their disabled signal is the border/
// text dimming (no saturated fill to blend), and zinc at 50% stays legible
// against both the white and the zinc-900 surfaces.

export type ButtonVariant = 'primary' | 'secondary' | 'destructive' | 'success' | 'ghost';
export type ButtonSize = 'sm' | 'md';
export type ButtonAlign = 'center' | 'start';

/** The system focus-visible ring (task 1.3 — the sticky save bar's treatment
 *  becomes the system-wide focus standard). */
export const FOCUS_RING =
    'focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-500';

const BASE = `inline-flex items-center gap-1.5 rounded font-medium transition-colors ${FOCUS_RING}`;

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
    // D9: the SOLID-fill variants carry a muted disabled fill at FULL opacity
    // (never a transparency blend — the disabled state must stay visibly
    // present on the bar in both themes); the outline/ghost variants keep the
    // opacity dim (their disabled signal is the border/text dimming — legible
    // in both themes; no saturated fill to blend).
    primary:
        'bg-primary text-white enabled:hover:bg-primary-hover disabled:bg-primary-disabled disabled:text-primary-disabled-text',
    secondary:
        'border border-zinc-300 text-zinc-700 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800',
    destructive:
        'bg-danger text-white enabled:hover:bg-danger-hover disabled:bg-danger-disabled disabled:text-danger-disabled-text',
    success: 'border border-success text-success-text hover:bg-success-soft disabled:opacity-50',
    ghost: 'text-zinc-600 hover:bg-zinc-100 disabled:opacity-50 dark:text-zinc-300 dark:hover:bg-zinc-800',
};

/** The danger tint (D3's trigger treatment): replaces the variant's colour
 *  classes with the danger text/soft scale — one red family for triggers.
 *  Disabled keeps the opacity dim (a text treatment, not a saturated fill —
 *  D9's rule: only the solid fills carry the muted-fill token). */
const DANGER_GHOST = 'text-danger-text hover:bg-danger-soft disabled:opacity-50';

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

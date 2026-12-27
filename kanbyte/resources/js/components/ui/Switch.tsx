import type { ReactNode } from 'react';

import { FOCUS_RING } from './Button';

// The Switch primitive (establish-design-system-and-ui-consistency D4): the
// on/off control — boolean settings render through it (never a true/false
// select). PRESENTATIONAL: the checked state + the change callback are owned
// by the caller (the draft mechanism keeps its behaviour — D8).
//
// SCOPE (D4b, the owner's SECOND ruling 2026-12-27): BOOLEAN settings ONLY —
// the theme toggles REVERTED to the iconic sun/moon aria-pressed button (a
// mode choice, not an on/off setting; the settings control mirrors the board's
// contract). The Convert ruling's theme-toggle clause is superseded.
//
// A11y contract: role="switch", aria-checked carries the state, the accessible
// name is the `label` (stable — the state rides aria-checked, not the name),
// keyboard-operable (a real button: Space/Enter activate). Both themes: the
// on track is the PRIMARY token (blue — distinct from the success-green "go"
// semantics and the danger-red; H6 recognition), the off track is the zinc
// neutral base; the knob is white in both themes.
//
// The track SHAPE (refine-settings-discoverability item 5 — D7): a BORDERED
// rounded rect echoing the FIELD_BASE vocabulary (`rounded border
// border-zinc-300 dark:border-zinc-700`) — NOT the borderless rounded-full
// iOS pill (the owner's "too much like old ios buttons"). The COLOUR
// semantics are PRESERVED (on = primary, off = zinc neutral — the complaint
// was the SHAPE, not the colour; H6 state signal kept); the knob is a white
// rounded square in both themes.

interface Props {
    /** The checked state (aria-checked carries it). */
    checked: boolean;
    /** Reports the flipped state — the caller owns what happens next. */
    onCheckedChange: (next: boolean) => void;
    /** The accessible name (aria-label + title fallback). */
    label: string;
    /** The visual affordance inside the knob (generic — no current caller). */
    icon?: ReactNode;
    disabled?: boolean;
    /** The title override (defaults to the label). */
    title?: string;
    testId?: string;
}

export function Switch({ checked, onCheckedChange, label, icon, disabled = false, title, testId }: Props) {
    return (
        <button
            type="button"
            role="switch"
            aria-checked={checked}
            aria-label={label}
            title={title ?? label}
            data-testid={testId}
            disabled={disabled}
            onClick={() => onCheckedChange(!checked)}
            className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded border border-zinc-300 transition-colors disabled:opacity-50 dark:border-zinc-700 ${FOCUS_RING} ${
                checked ? 'bg-primary' : 'bg-zinc-200 dark:bg-zinc-700'
            }`}
        >
            <span
                className={`pointer-events-none absolute flex h-4 w-4 items-center justify-center rounded bg-white text-zinc-500 shadow transition-transform dark:text-zinc-600 ${
                    checked ? 'translate-x-4' : 'translate-x-0.5'
                }`}
            >
                {icon}
            </span>
        </button>
    );
}

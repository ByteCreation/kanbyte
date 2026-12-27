import type { ReactNode } from 'react';

import { FOCUS_RING } from './Button';

// The Switch primitive (establish-design-system-and-ui-consistency D4): the
// on/off control — boolean settings render through it (never a true/false
// select), and the theme toggle is a switch too (dark = checked; the owner's
// ruling). PRESENTATIONAL: the checked state + the change callback are owned
// by the caller (the draft mechanism / lib/theme keep their behaviour — D8).
//
// A11y contract: role="switch", aria-checked carries the state, the accessible
// name is the `label` (stable — the state rides aria-checked, not the name),
// keyboard-operable (a real button: Space/Enter activate). Both themes: the
// on track is the PRIMARY token (blue — distinct from the success-green "go"
// semantics and the danger-red; H6 recognition), the off track is the zinc
// neutral base; the knob is white in both themes.

interface Props {
    /** The checked state (aria-checked carries it). */
    checked: boolean;
    /** Reports the flipped state — the caller owns what happens next. */
    onCheckedChange: (next: boolean) => void;
    /** The accessible name (aria-label + title fallback). */
    label: string;
    /** The visual affordance inside the knob (the theme switch's sun/moon). */
    icon?: ReactNode;
    disabled?: boolean;
    /** The title override (the theme switch's conditional hint). */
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
            className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors disabled:opacity-50 ${FOCUS_RING} ${
                checked ? 'bg-primary' : 'bg-zinc-200 dark:bg-zinc-700'
            }`}
        >
            <span
                className={`pointer-events-none absolute flex h-4 w-4 items-center justify-center rounded-full bg-white text-zinc-500 shadow transition-transform dark:text-zinc-600 ${
                    checked ? 'translate-x-[1.125rem]' : 'translate-x-0.5'
                }`}
            >
                {icon}
            </span>
        </button>
    );
}

import { useId } from 'react';
import type { InputHTMLAttributes } from 'react';

import { FOCUS_RING } from './Button';

// The TextInput primitive (establish-design-system-and-ui-consistency D1):
// the consistent input border/bg/focus/disabled vocabulary — the ad-hoc
// `rounded border border-zinc-300 ...` strings consolidate here. Layout widths
// stay with the caller (className merge); the primitive owns the state
// vocabulary. The ERROR state is new to the system (task 2.1): `invalid` tints
// the border with the danger token + aria-invalid, and `error` renders the
// message beneath (wired via aria-describedby) — the input's validation state
// becomes a system feature, not page-local markup.

/** The shared field base (TextInput / TextArea / SelectInput) — border, bg,
 *  focus, disabled. */
export const FIELD_BASE = `rounded border border-zinc-300 bg-white px-2 py-1 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 disabled:opacity-50 ${FOCUS_RING}`;

/** The invalid (error) border tint — the danger token. */
export const FIELD_INVALID = 'border-danger';

interface Props extends InputHTMLAttributes<HTMLInputElement> {
    /** The error state: danger border + aria-invalid. */
    invalid?: boolean;
    /** The validation message rendered beneath the input (aria-describedby). */
    error?: string | null;
    /** The message's test id (the page's pinned locator). */
    errorTestId?: string;
}

export function TextInput({ invalid = false, error, errorTestId, className = '', id, ...rest }: Props) {
    const messageId = useId();
    const describedBy = error != null && error !== '' ? messageId : undefined;

    return (
        <>
            <input
                id={id}
                aria-invalid={invalid || error != null ? true : undefined}
                aria-describedby={describedBy}
                className={`${FIELD_BASE} ${invalid || error != null ? FIELD_INVALID : ''} ${className}`}
                {...rest}
            />
            {error != null && error !== '' && (
                <p id={messageId} data-testid={errorTestId} className="mt-1 text-xs text-danger-text">
                    {error}
                </p>
            )}
        </>
    );
}

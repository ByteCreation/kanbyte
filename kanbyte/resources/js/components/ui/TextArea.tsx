import { useId } from 'react';
import type { TextareaHTMLAttributes } from 'react';

import { FIELD_BASE, FIELD_INVALID } from './TextInput';

// The TextArea primitive (establish-design-system-and-ui-consistency D1): the
// same field vocabulary as TextInput (border/bg/focus/disabled + the NEW error
// state); rows/width stay with the caller.

interface Props extends TextareaHTMLAttributes<HTMLTextAreaElement> {
    /** The error state: danger border + aria-invalid. */
    invalid?: boolean;
    /** The validation message rendered beneath the textarea. */
    error?: string | null;
    /** The message's test id. */
    errorTestId?: string;
}

export function TextArea({ invalid = false, error, errorTestId, className = '', id, ...rest }: Props) {
    const messageId = useId();
    const describedBy = error != null && error !== '' ? messageId : undefined;

    return (
        <>
            <textarea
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

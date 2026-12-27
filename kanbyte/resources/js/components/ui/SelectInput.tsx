import type { SelectHTMLAttributes } from 'react';

import { FIELD_BASE } from './TextInput';

// The SelectInput primitive (establish-design-system-and-ui-consistency D1):
// the consistent select styling + focus (the bordered-input de facto language,
// tokenized). Options stay with the caller; widths/constraints (min-w-0,
// max-w, truncate) are layout — className merge.

interface Props extends SelectHTMLAttributes<HTMLSelectElement> {}

export function SelectInput({ className = '', children, ...rest }: Props) {
    return (
        <select className={`${FIELD_BASE} ${className}`} {...rest}>
            {children}
        </select>
    );
}

import type { ReactNode } from 'react';

// The Card primitive (establish-design-system-and-ui-consistency D1): the
// card/container treatment (rounded-lg border bg-white dark:...) — the
// ad-hoc card classes consolidate here. `floating` is the OVERLAY surface
// variant (shadow-lg + the lighter dark border the board popups use — the
// popups are cards that float, one vocabulary). Layout/positioning classes
// stay with the caller (className merge); `as` keeps the semantic element
// (article for the ticket card, ul for the lists).

interface Props {
    as?: 'div' | 'article' | 'section' | 'ul' | 'li';
    className?: string;
    title?: string;
    children: ReactNode;
    [key: `data-${string}`]: string | undefined;
}

const BASE = 'rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900';
const FLOATING = 'shadow-lg dark:border-zinc-700';

export function Card({ as: Tag = 'div', className = '', title, children, ...rest }: Props) {
    return (
        <Tag className={`${BASE} ${className}`} title={title} {...rest}>
            {children}
        </Tag>
    );
}

/** The overlay-surface class pair (popups) — exported for the primitives that
 *  render their own popup shell (ConfirmPopup). */
export const CARD_FLOATING_CLASSES = `${BASE} ${FLOATING}`;

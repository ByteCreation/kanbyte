import { useEffect, useState } from 'react';

import { subscribeToActionErrors } from '../../lib/boardActions';
import { FOCUS_RING } from '../ui/Button';

// The action-error toast stack (Phase F-2): the ONE error surface every
// board control reports to (lib/boardActions). Toasts auto-dismiss after a
// few seconds and dismiss on click; the newest lands at the bottom. Rendered
// once by the Board page.
//
// Design system (establish-design-system-and-ui-consistency task 2.3): the
// visual treatment is standardized to the DANGER token scale (the toast IS
// the danger surface — one red family with the destructive controls); the
// behaviour (one shared channel, TTL, click-to-dismiss) is unchanged.

interface Toast {
    id: number;
    message: string;
}

const TOAST_TTL_MS = 6_000;

let nextToastId = 1;

export function ActionToasts() {
    const [toasts, setToasts] = useState<Toast[]>([]);

    useEffect(
        () =>
            subscribeToActionErrors((message) => {
                const toast = { id: nextToastId++, message };
                setToasts((current) => [...current, toast]);
                window.setTimeout(() => {
                    setToasts((current) => current.filter((item) => item.id !== toast.id));
                }, TOAST_TTL_MS);
            }),
        [],
    );

    if (toasts.length === 0) {
        return null;
    }

    return (
        <div
            aria-live="polite"
            data-testid="action-toasts"
            className="fixed bottom-4 right-4 z-50 flex w-80 flex-col gap-2"
        >
            {toasts.map((toast) => (
                <button
                    key={toast.id}
                    type="button"
                    onClick={() => setToasts((current) => current.filter((item) => item.id !== toast.id))}
                    className={`rounded-lg border border-danger-border bg-danger-soft px-3 py-2 text-left text-xs text-danger-text-strong shadow-lg hover:bg-danger-border ${FOCUS_RING}`}
                    title="Click to dismiss"
                >
                    {toast.message}
                </button>
            ))}
        </div>
    );
}

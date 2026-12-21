import { useEffect, useState } from 'react';

import { subscribeToActionErrors } from '../../lib/boardActions';

// The action-error toast stack (Phase F-2): the ONE error surface every
// board control reports to (lib/boardActions). Toasts auto-dismiss after a
// few seconds and dismiss on click; the newest lands at the bottom. Rendered
// once by the Board page.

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
                    className="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-left text-xs text-red-700 shadow-lg hover:bg-red-100 dark:border-red-900 dark:bg-red-950 dark:text-red-300 dark:hover:bg-red-900"
                    title="Click to dismiss"
                >
                    {toast.message}
                </button>
            ))}
        </div>
    );
}

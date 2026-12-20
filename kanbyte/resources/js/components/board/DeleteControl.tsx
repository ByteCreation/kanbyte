import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { performAction } from '../../lib/boardActions';
import { XIcon } from './icons';

// The red X delete control (Phase F-2; board-ui R3; ticket-lifecycle R4):
// deletes ONLY after a confirmation popup. Dismissing the popup (Cancel,
// outside click, Escape) makes NO call and emits NO event — the endpoint
// takes the CONFIRMED action only (parity matrix, Red X row). Confirming
// calls `DELETE /api/tickets/{reference}` (soft delete — agents restore via
// the restore endpoint); failures surface through the shared toast channel.

interface Props {
    reference: string;
}

export function DeleteControl({ reference }: Props) {
    const [open, setOpen] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const container = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!open) {
            return;
        }
        const onPointerDown = (event: MouseEvent) => {
            if (!container.current?.contains(event.target as Node)) {
                setOpen(false);
            }
        };
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setOpen(false);
            }
        };
        document.addEventListener('mousedown', onPointerDown);
        document.addEventListener('keydown', onKeyDown);
        return () => {
            document.removeEventListener('mousedown', onPointerDown);
            document.removeEventListener('keydown', onKeyDown);
        };
    }, [open]);

    const confirm = async () => {
        if (deleting) {
            return;
        }
        setDeleting(true);
        const ok = await performAction(`/api/tickets/${encodeURIComponent(reference)}`, { method: 'DELETE' });
        setDeleting(false);
        if (ok) {
            setOpen(false);
            router.reload();
        }
    };

    return (
        <div className="relative" ref={container}>
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                aria-expanded={open}
                aria-label={`Delete ${reference}`}
                title={`Delete ${reference}`}
                className="inline-flex h-6 w-6 items-center justify-center rounded text-red-500 hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950"
            >
                <XIcon className="h-3.5 w-3.5" />
            </button>

            {open && (
                <div className="absolute bottom-7 right-0 z-20 w-64 space-y-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg dark:border-zinc-700 dark:bg-zinc-900">
                    <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">
                        Soft-delete <span className="font-mono">{reference}</span>?
                    </p>
                    <p className="text-[11px] text-zinc-500 dark:text-zinc-400">
                        The ticket leaves the board. Soft delete — it is never destroyed, and agents can restore it.
                    </p>
                    <div className="flex justify-end gap-2">
                        <button
                            type="button"
                            onClick={() => setOpen(false)}
                            className="rounded px-2 py-1 text-xs text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                        >
                            Cancel
                        </button>
                        <button
                            type="button"
                            onClick={confirm}
                            disabled={deleting}
                            className="rounded bg-red-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                        >
                            {deleting ? 'Deleting…' : 'Delete'}
                        </button>
                    </div>
                </div>
            )}
        </div>
    );
}

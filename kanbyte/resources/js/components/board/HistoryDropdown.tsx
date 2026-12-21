import { useEffect, useRef, useState } from 'react';

import type { HistoryResponse } from '../../types/board';
import { ClockIcon, TriangleIcon } from './icons';

// The History dropdown (Phase F-1; task 6.6; history-and-event-log R2):
// the ticket's event timeline + its database reference at the bottom for
// direct database lookup.
//
// Thin client (decision 9): the dropdown reads the parity endpoint
// `GET /api/tickets/{reference}/history` (no bearer token ⇒ the HumanUi
// channel carries tickets:read) — the same timeline the API serves; the UI
// assembles nothing. Functional in F-1 because it is a pure read view.

interface Props {
    reference: string;
}

type LoadState =
    | { status: 'idle' }
    | { status: 'loading' }
    | { status: 'error' }
    | { status: 'ready'; data: HistoryResponse };

/** Humanises a stored event kind (`ticket_created` → `Ticket created`); the
 *  canonical stored form stays in the row's title attribute. */
function humaniseKind(kind: string): string {
    const words = kind.split('_').join(' ');
    return words.charAt(0).toUpperCase() + words.slice(1);
}

export function HistoryDropdown({ reference }: Props) {
    const [open, setOpen] = useState(false);
    const [state, setState] = useState<LoadState>({ status: 'idle' });
    const container = useRef<HTMLDivElement>(null);
    const fetched = useRef(false);

    // Lazy fetch on first open (the timeline is read when the user asks for
    // it — not on board render).
    useEffect(() => {
        if (!open || fetched.current) {
            return;
        }
        fetched.current = true;
        setState({ status: 'loading' });
        fetch(`/api/tickets/${encodeURIComponent(reference)}/history`, {
            headers: { Accept: 'application/json' },
        })
            .then((response) => {
                if (!response.ok) {
                    throw new Error(`history request failed (${response.status})`);
                }
                return response.json() as Promise<HistoryResponse>;
            })
            .then((data) => setState({ status: 'ready', data }))
            .catch(() => setState({ status: 'error' }));
    }, [open, reference]);

    // Close on outside click or Escape.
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

    return (
        <div className="relative" ref={container}>
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                aria-expanded={open}
                className="inline-flex items-center gap-1.5 rounded border border-zinc-300 px-2 py-1 text-xs text-zinc-600 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
            >
                <ClockIcon className="h-3.5 w-3.5" />
                History
                <TriangleIcon />
            </button>

            {open && (
                <div
                    data-testid="history-panel"
                    className="absolute right-0 z-20 mt-1 w-80 rounded-lg border border-zinc-200 bg-white shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
                >
                    <div className="max-h-80 overflow-y-auto p-3">
                        {state.status === 'idle' || state.status === 'loading' ? (
                            <p className="text-xs text-zinc-500">Loading history…</p>
                        ) : null}
                        {state.status === 'error' ? (
                            <p className="text-xs text-red-600 dark:text-red-400">History could not be loaded.</p>
                        ) : null}
                        {state.status === 'ready' ? (
                            <>
                                {state.data.history.events.length === 0 ? (
                                    <p className="text-xs text-zinc-500">No events recorded yet.</p>
                                ) : (
                                    <ol className="space-y-2">
                                        {state.data.history.events.map((event) => (
                                            <li key={event.seq} className="text-xs">
                                                <div className="flex items-baseline gap-1.5">
                                                    <span className="font-mono text-[10px] text-zinc-400">
                                                        #{event.seq}
                                                    </span>
                                                    <span className="font-medium" title={event.kind}>
                                                        {humaniseKind(event.kind)}
                                                    </span>
                                                    {event.stage !== null && (
                                                        <span className="rounded bg-zinc-100 px-1 text-[10px] text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400">
                                                            {event.stage}
                                                        </span>
                                                    )}
                                                    <span
                                                        className="ml-auto text-[10px] text-zinc-400"
                                                        title={event.occurred_at}
                                                    >
                                                        {event.actor}
                                                    </span>
                                                </div>
                                                <p className="mt-0.5 break-words text-zinc-600 dark:text-zinc-300">
                                                    {event.detail}
                                                </p>
                                            </li>
                                        ))}
                                    </ol>
                                )}
                            </>
                        ) : null}
                    </div>
                    {/* The database reference at the bottom (history-and-event-log
                        R2): direct database lookup for the ticket. */}
                    <div className="border-t border-zinc-200 px-3 py-2 text-[11px] text-zinc-500 dark:border-zinc-700 dark:text-zinc-400">
                        {state.status === 'ready' ? (
                            <>
                                Database reference:{' '}
                                <span className="font-mono font-semibold text-zinc-700 dark:text-zinc-200">
                                    #{state.data.history.database_id}
                                </span>{' '}
                                · {state.data.history.ticket.reference}
                            </>
                        ) : (
                            <span className="font-mono">{reference}</span>
                        )}
                    </div>
                </div>
            )}
        </div>
    );
}

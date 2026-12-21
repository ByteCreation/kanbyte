import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { performAction } from '../../lib/boardActions';
import type { TodoResource, TodoStatus } from '../../types/board';
import { AgentAvatar } from './AgentAvatar';
import { CheckIcon, PencilIcon, PauseIcon } from './icons';

// The card's artifact rows (board-ui R2; artifacts-and-todos R3/R4): one row
// per todo of the ticket's artifact — its status icon and its assigned-agent
// identity. Record-only todos (review findings) are display-only and greyed
// out (R3).
//
// Phase F-2 — the todo popup (board-ui R6; task 6.4):
//
//   - an IN-PROGRESS todo's edit control (the pencil icon) opens a popup
//     offering PAUSE or SEND-MESSAGE; pause posts to the todo's pause
//     endpoint and the row icon swaps to the pause icon (the server's status
//     is the source of truth — the swap comes from the reload, not a local
//     toggle); send-message posts the typed prompt to the message endpoint
//     (delivered to the executing agent, logged as an event);
//   - a PAUSED todo's pause icon IS the resume control — pressing it again
//     resumes (the spec's "pressing it again SHALL resume");
//   - record-only / future / complete rows stay display-only (record-only
//     rows are NOT actioned — R3);
//   - on Done cards (`canAction` false) every row is display-only: the API
//     refuses todo actions on Done tickets (409), so no trigger renders.
//
// Errors surface through the shared toast channel (lib/boardActions).

interface Props {
    item: TodoResource;
    /** The row's position within the ticket's artifact (1-based). */
    index: number;
    /** False on Done cards — the row renders without edit controls. */
    canAction: boolean;
}

function StatusIcon({ status, index }: { status: TodoStatus; index: number }) {
    switch (status) {
        case 'complete':
            return (
                <span
                    title="Complete"
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-green-600 text-white"
                >
                    <CheckIcon className="h-3 w-3" />
                </span>
            );
        case 'in-progress':
            return (
                <span
                    title="In progress"
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-blue-600 text-white"
                >
                    <PencilIcon className="h-3 w-3" />
                </span>
            );
        case 'paused':
            return (
                <span
                    title="Paused"
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-amber-500 text-white"
                >
                    <PauseIcon className="h-2.5 w-2.5" />
                </span>
            );
        default:
            // future / record-only: the greyed numbered circle (the wireframe's
            // "Future todo item so greyed out" rows).
            return (
                <span
                    title={status === 'record-only' ? 'Record only (review finding)' : 'Future'}
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-zinc-400 text-[10px] font-semibold text-white dark:bg-zinc-600"
                >
                    {index}
                </span>
            );
    }
}

export function TodoRow({ item, index, canAction }: Props) {
    const greyed = item.status === 'record-only' || item.status === 'future';
    const [popupOpen, setPopupOpen] = useState(false);
    const [messageMode, setMessageMode] = useState(false);
    const [message, setMessage] = useState('');
    const [pending, setPending] = useState(false);
    const container = useRef<HTMLDivElement>(null);

    // Close the popup on outside click or Escape (the HistoryDropdown
    // pattern); reset the message mode so reopening starts at the choices.
    useEffect(() => {
        if (!popupOpen) {
            setMessageMode(false);
            return;
        }
        const onPointerDown = (event: MouseEvent) => {
            if (!container.current?.contains(event.target as Node)) {
                setPopupOpen(false);
            }
        };
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setPopupOpen(false);
            }
        };
        document.addEventListener('mousedown', onPointerDown);
        document.addEventListener('keydown', onKeyDown);
        return () => {
            document.removeEventListener('mousedown', onPointerDown);
            document.removeEventListener('keydown', onKeyDown);
        };
    }, [popupOpen]);

    const run = async (url: string, body?: Record<string, string>) => {
        if (pending) {
            return;
        }
        setPending(true);
        const ok = await performAction(url, {
            method: 'POST',
            body: body === undefined ? undefined : JSON.stringify(body),
        });
        setPending(false);
        if (ok) {
            setPopupOpen(false);
            setMessage('');
            router.reload();
        }
    };

    return (
        <li
            data-testid={`todo-row-${item.id}`}
            className={`flex items-center gap-2 ${greyed ? 'text-zinc-400 dark:text-zinc-500' : ''}`}
        >
            <div className="relative shrink-0" ref={container}>
                {item.status === 'in-progress' && canAction ? (
                    // The edit control: opens the pause/message popup.
                    <button
                        type="button"
                        onClick={() => setPopupOpen((value) => !value)}
                        aria-expanded={popupOpen}
                        aria-label={`Edit todo ${item.id}`}
                        title={`Edit ${item.id} — pause or send a message`}
                        className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-blue-600 text-white hover:bg-blue-500"
                    >
                        <PencilIcon className="h-3 w-3" />
                    </button>
                ) : item.status === 'paused' && canAction ? (
                    // The pause icon IS the resume control (board-ui R6:
                    // "pressing it again SHALL resume").
                    <button
                        type="button"
                        onClick={() => run(`/api/todos/${encodeURIComponent(item.id)}/resume`)}
                        disabled={pending}
                        aria-label={`Resume todo ${item.id}`}
                        title={`Resume ${item.id}`}
                        className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-amber-500 text-white hover:bg-amber-400 disabled:opacity-50"
                    >
                        <PauseIcon className="h-2.5 w-2.5" />
                    </button>
                ) : (
                    <StatusIcon status={item.status} index={index} />
                )}

                {popupOpen && item.status === 'in-progress' && (
                    <div className="absolute left-0 top-6 z-20 w-60 space-y-2 rounded-lg border border-zinc-200 bg-white p-2 shadow-lg dark:border-zinc-700 dark:bg-zinc-900">
                        {messageMode ? (
                            <>
                                <p className="text-[11px] font-medium text-zinc-700 dark:text-zinc-200">
                                    Message the agent executing <span className="font-mono">{item.id}</span>
                                </p>
                                <textarea
                                    value={message}
                                    onChange={(event) => setMessage(event.target.value)}
                                    placeholder="Type the prompt for the executing agent…"
                                    required
                                    rows={3}
                                    className="w-full rounded border border-zinc-300 px-2 py-1.5 text-xs dark:border-zinc-700 dark:bg-zinc-800"
                                />
                                <div className="flex justify-end gap-2">
                                    <button
                                        type="button"
                                        onClick={() => setMessageMode(false)}
                                        className="rounded px-2 py-1 text-xs text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                                    >
                                        Back
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() =>
                                            run(`/api/todos/${encodeURIComponent(item.id)}/message`, { message })
                                        }
                                        disabled={pending || message.trim() === ''}
                                        className="rounded bg-zinc-900 px-2.5 py-1 text-xs font-medium text-white disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900"
                                    >
                                        {pending ? 'Sending…' : 'Send'}
                                    </button>
                                </div>
                            </>
                        ) : (
                            <div className="flex flex-col gap-1.5">
                                <button
                                    type="button"
                                    onClick={() => run(`/api/todos/${encodeURIComponent(item.id)}/pause`)}
                                    disabled={pending}
                                    className="rounded border border-zinc-300 px-2 py-1 text-left text-xs text-zinc-700 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
                                >
                                    Pause this todo
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setMessageMode(true)}
                                    className="rounded border border-zinc-300 px-2 py-1 text-left text-xs text-zinc-700 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
                                >
                                    Send message…
                                </button>
                            </div>
                        )}
                    </div>
                )}
            </div>

            <div className="min-w-0 flex-1">
                <div className="truncate text-xs font-medium" title={item.id}>
                    {item.id}
                </div>
                {/* The todo's own content (add-todo-creation D5): the
                    builder-generated task text / blocker note under the id —
                    truncated, full text on hover; greyed with the row for
                    record-only/future like the rest. */}
                {item.description !== null && (
                    <p
                        className={`truncate text-[11px] ${greyed ? '' : 'text-zinc-500 dark:text-zinc-400'}`}
                        title={item.description}
                    >
                        {item.description}
                    </p>
                )}
            </div>
            {/* The assigned-agent identity (artifacts-and-todos R4: the
                agent-chosen icon). Avatar source per gap G4 — see
                AgentAvatar for the documented fallback. */}
            <span className="flex shrink-0 items-center gap-1" title={item.assigned_agent ?? 'No assigned agent'}>
                <AgentAvatar agent={item.assigned_agent} className="h-5 w-5 text-[9px]" />
                {item.assigned_agent !== null && (
                    <span className="max-w-24 truncate text-[10px] text-zinc-500 dark:text-zinc-400">
                        {item.assigned_agent}
                    </span>
                )}
            </span>
        </li>
    );
}

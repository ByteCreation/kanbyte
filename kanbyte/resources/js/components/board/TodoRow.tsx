import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { performAction } from '../../lib/boardActions';
import type { AgentRegistryEntry, TodoResource, TodoStatus } from '../../types/board';
import { Button } from '../ui/Button';
import { FOCUS_RING } from '../ui/Button';
import { CARD_FLOATING_CLASSES } from '../ui/Card';
import { TextArea } from '../ui/TextArea';
import { AgentAvatar } from './AgentAvatar';
import { CheckIcon, PencilIcon, PauseIcon, TriangleIcon } from './icons';

// The card's artifact rows (board-ui R2; artifacts-and-todos R3/R4): one row
// per todo of the ticket's artifact — its status icon and its assigned-agent
// identity. Record-only todos (review findings) are display-only and greyed
// out (R3).
//
// Phase F-2 — the todo popup (board-ui R6; task 6.4):
//
//   - an IN-PROGRESS todo's edit control (the pencil icon) opens a popup
//     offering PAUSE, SEND-MESSAGE, or EDIT-DESCRIPTION; pause posts to the
//     todo's pause endpoint and the row icon swaps to the pause icon (the
//     server's status is the source of truth — the swap comes from the
//     reload, not a local toggle); send-message posts the typed prompt to
//     the message endpoint (delivered to the executing agent, logged as an
//     event); edit-description saves the typed text through the EXISTING
//     PATCH /api/todos/{todo_id} (logs the existing todo_description_updated
//     event; the artifact versions stay untouched);
//   - a PAUSED todo's pause icon IS the resume control — pressing it again
//     resumes (the spec's "pressing it again SHALL resume");
//   - record-only / future / complete rows stay display-only (record-only
//     rows are NOT actioned — R3);
//   - on Done cards (`canAction` false) every row is display-only: the API
//     refuses todo actions on Done tickets (409), so no trigger renders.
//
// The artifact-row chevron (fix-board-control-gaps): EVERY row renders the
// wireframe's expand triangle (overall.drawio) — pure client-side rendering
// of the row's own payload data (full id, status, assigned agent,
// untruncated description; no endpoint, no event; client-local state per
// row).
//
// Errors surface through the shared toast channel (lib/boardActions).

interface Props {
    item: TodoResource;
    /** The row's position within the ticket's artifact (1-based). */
    index: number;
    /** False on Done cards — the row renders without edit controls. */
    canAction: boolean;
    /** The agent registry (the board page's `agents` prop): the row's
     * assigned-agent avatar resolves its icon by name from the same list
     * (add-agent-registry D6 — todo `assigned_agent` stays FREE-FORM; unknown
     * names keep the initials fallback). */
    agents: AgentRegistryEntry[];
}

function StatusIcon({ status, index }: { status: TodoStatus; index: number }) {
    // The row's status iconography (the wireframe's circles) — the colours are
    // the SEMANTIC tokens (success = complete, primary = in progress, warning =
    // paused; zinc = future/record-only). The circles are the row's display
    // language (the edit/resume triggers share the same slot), not button-
    // vocabulary controls — they keep the compact circle geometry.
    switch (status) {
        case 'complete':
            return (
                <span
                    title="Complete"
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-success text-white"
                >
                    <CheckIcon className="h-3 w-3" />
                </span>
            );
        case 'in-progress':
            return (
                <span
                    title="In progress"
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary text-white"
                >
                    <PencilIcon className="h-3 w-3" />
                </span>
            );
        case 'paused':
            return (
                <span
                    title="Paused"
                    className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-warning text-white"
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

export function TodoRow({ item, index, canAction, agents }: Props) {
    const greyed = item.status === 'record-only' || item.status === 'future';
    const [popupOpen, setPopupOpen] = useState(false);
    const [messageMode, setMessageMode] = useState(false);
    const [editMode, setEditMode] = useState(false);
    const [message, setMessage] = useState('');
    const [description, setDescription] = useState('');
    const [expanded, setExpanded] = useState(false);
    const [pending, setPending] = useState(false);
    const container = useRef<HTMLDivElement>(null);

    // Close the popup on outside click or Escape (the HistoryDropdown
    // pattern); reset the popup modes so reopening starts at the choices.
    useEffect(() => {
        if (!popupOpen) {
            setMessageMode(false);
            setEditMode(false);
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

    const run = async (url: string, body?: Record<string, string>, method: 'POST' | 'PATCH' = 'POST') => {
        if (pending) {
            return;
        }
        setPending(true);
        const ok = await performAction(url, {
            method,
            body: body === undefined ? undefined : JSON.stringify(body),
        });
        setPending(false);
        if (ok) {
            setPopupOpen(false);
            setMessage('');
            setDescription('');
            router.reload();
        }
    };

    return (
        <li
            data-testid={`todo-row-${item.id}`}
            className={`flex flex-wrap items-center gap-2 ${greyed ? 'text-zinc-400 dark:text-zinc-500' : ''}`}
        >
            {/* The wireframe's expand chevron (overall.drawio): pure
                client-side rendering of this row's own payload data — no
                endpoint, no event; client-local state per row. Renders on
                EVERY row (display-only rows included: it is not an action
                control). */}
            <button
                type="button"
                onClick={() => setExpanded((value) => !value)}
                aria-expanded={expanded}
                aria-label={`${expanded ? 'Collapse' : 'Expand'} todo ${item.id}`}
                title={expanded ? `Collapse ${item.id}` : `Expand ${item.id} — full todo details`}
                className={`inline-flex h-5 w-5 shrink-0 items-center justify-center rounded hover:bg-zinc-100 dark:hover:bg-zinc-800 ${FOCUS_RING}`}
            >
                <TriangleIcon className={`h-2 w-2 transition-transform ${expanded ? '' : '-rotate-90'}`} />
            </button>
            <div className="relative shrink-0" ref={container}>
                {item.status === 'in-progress' && canAction ? (
                    // The edit control: opens the pause/message/description popup.
                    // The trigger shares the row's status-circle iconography
                    // (the in-progress circle, token-primary) — it IS the
                    // circle, made actionable.
                    <button
                        type="button"
                        onClick={() => setPopupOpen((value) => !value)}
                        aria-expanded={popupOpen}
                        aria-label={`Edit todo ${item.id}`}
                        title={`Edit ${item.id} — pause, message, or edit the description`}
                        className={`inline-flex h-5 w-5 items-center justify-center rounded-full bg-primary text-white hover:bg-primary-hover ${FOCUS_RING}`}
                    >
                        <PencilIcon className="h-3 w-3" />
                    </button>
                ) : item.status === 'paused' && canAction ? (
                    // The pause icon IS the resume control (board-ui R6:
                    // "pressing it again SHALL resume") — the paused circle
                    // (token-warning), made actionable.
                    <button
                        type="button"
                        onClick={() => run(`/api/todos/${encodeURIComponent(item.id)}/resume`)}
                        disabled={pending}
                        aria-label={`Resume todo ${item.id}`}
                        title={`Resume ${item.id}`}
                        className={`inline-flex h-5 w-5 items-center justify-center rounded-full bg-warning text-white hover:opacity-85 disabled:opacity-50 ${FOCUS_RING}`}
                    >
                        <PauseIcon className="h-2.5 w-2.5" />
                    </button>
                ) : (
                    <StatusIcon status={item.status} index={index} />
                )}

                {popupOpen && item.status === 'in-progress' && (
                    <div className={`${CARD_FLOATING_CLASSES} absolute left-0 top-6 z-20 w-60 space-y-2 p-2`}>
                        {messageMode ? (
                            <>
                                <p className="text-[11px] font-medium text-zinc-700 dark:text-zinc-200">
                                    Message the agent executing <span className="font-mono">{item.id}</span>
                                </p>
                                <TextArea
                                    value={message}
                                    onChange={(event) => setMessage(event.target.value)}
                                    placeholder="Type the prompt for the executing agent…"
                                    required
                                    rows={3}
                                    className="w-full"
                                />
                                <div className="flex justify-end gap-2">
                                    <Button variant="ghost" size="sm" onClick={() => setMessageMode(false)}>
                                        Back
                                    </Button>
                                    <Button
                                        variant="primary"
                                        size="sm"
                                        onClick={() =>
                                            run(`/api/todos/${encodeURIComponent(item.id)}/message`, { message })
                                        }
                                        disabled={message.trim() === ''}
                                        pending={pending}
                                        pendingLabel="Sending…"
                                    >
                                        Send
                                    </Button>
                                </div>
                            </>
                        ) : editMode ? (
                            <>
                                <p className="text-[11px] font-medium text-zinc-700 dark:text-zinc-200">
                                    Edit the description of <span className="font-mono">{item.id}</span>
                                </p>
                                <TextArea
                                    value={description}
                                    onChange={(event) => setDescription(event.target.value)}
                                    placeholder="Type the todo's description — a blocker note or refinement…"
                                    required
                                    rows={3}
                                    className="w-full"
                                />
                                <div className="flex justify-end gap-2">
                                    <Button variant="ghost" size="sm" onClick={() => setEditMode(false)}>
                                        Back
                                    </Button>
                                    <Button
                                        variant="primary"
                                        size="sm"
                                        onClick={() =>
                                            run(`/api/todos/${encodeURIComponent(item.id)}`, { description }, 'PATCH')
                                        }
                                        disabled={description.trim() === ''}
                                        pending={pending}
                                        pendingLabel="Saving…"
                                    >
                                        Save
                                    </Button>
                                </div>
                            </>
                        ) : (
                            <div className="flex flex-col gap-1.5">
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => run(`/api/todos/${encodeURIComponent(item.id)}/pause`)}
                                    pending={pending}
                                    align="start"
                                    className="w-full"
                                >
                                    Pause this todo
                                </Button>
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => setMessageMode(true)}
                                    align="start"
                                    className="w-full"
                                >
                                    Send message…
                                </Button>
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => {
                                        setDescription(item.description ?? '');
                                        setEditMode(true);
                                    }}
                                    align="start"
                                    className="w-full"
                                >
                                    Edit description…
                                </Button>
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
                agent-chosen icon). Avatar source: the registry resolves the
                icon by name (add-agent-registry D6); unknown/missing names
                keep the documented initials fallback — see AgentAvatar. */}
            <span className="flex shrink-0 items-center gap-1" title={item.assigned_agent ?? 'No assigned agent'}>
                <AgentAvatar agent={item.assigned_agent} agents={agents} className="h-5 w-5 text-[10px]" />
                {item.assigned_agent !== null && (
                    <span className="max-w-24 truncate text-[10px] text-zinc-500 dark:text-zinc-400">
                        {item.assigned_agent}
                    </span>
                )}
            </span>

            {/* The expanded detail (fix-board-control-gaps): the todo's FULL
                details — id, status, assigned agent, untruncated description —
                all from data the card payload already carries (the collapsed
                row's truncation is display-only). No endpoint, no event. */}
            {expanded && (
                <div
                    data-testid={`todo-detail-${item.id}`}
                    className="w-full rounded border border-zinc-100 bg-zinc-50 p-2 text-[11px] dark:border-zinc-800 dark:bg-zinc-800/50"
                >
                    <p>
                        <span className="text-zinc-400 dark:text-zinc-500">id: </span>
                        <span className="font-mono">{item.id}</span>
                    </p>
                    <p>
                        <span className="text-zinc-400 dark:text-zinc-500">status: </span>
                        {item.status}
                    </p>
                    <p>
                        <span className="text-zinc-400 dark:text-zinc-500">assigned agent: </span>
                        {item.assigned_agent ?? 'unassigned'}
                    </p>
                    {item.description !== null && (
                        <p className="mt-1 break-words leading-relaxed">{item.description}</p>
                    )}
                </div>
            )}
        </li>
    );
}

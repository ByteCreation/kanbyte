import type { TodoResource, TodoStatus } from '../../types/board';
import { AgentAvatar } from './AgentAvatar';
import { CheckIcon, PencilIcon, PauseIcon } from './icons';

// The card's artifact rows (board-ui R2; artifacts-and-todos R3/R4): one row
// per todo of the ticket's artifact — its status icon and its assigned-agent
// identity. Record-only todos (review findings) are display-only and greyed
// out (R3); the in-progress edit control (todo pause/message popup) is an
// F-2 concern — F-1 renders the row's display state only.

interface Props {
    item: TodoResource;
    /** The row's position within the ticket's artifact (1-based). */
    index: number;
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

export function TodoRow({ item, index }: Props) {
    const greyed = item.status === 'record-only' || item.status === 'future';

    return (
        <li className={`flex items-center gap-2 ${greyed ? 'text-zinc-400 dark:text-zinc-500' : ''}`}>
            <StatusIcon status={item.status} index={index} />
            <span className="min-w-0 flex-1 truncate text-xs font-medium" title={item.id}>
                {item.id}
            </span>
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

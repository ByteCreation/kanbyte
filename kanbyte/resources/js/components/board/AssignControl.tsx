import { router } from '@inertiajs/react';
import { useState } from 'react';

import { performAction } from '../../lib/boardActions';
import type { AgentRegistryEntry } from '../../types/board';

// The board's Assign control (add-agent-registry; board-ui): the agent
// dropdown on every non-terminal card's footer control row — the ENABLED
// registry agents + "unassigned" (Done cards render no Assign control; the
// endpoint's 409 refusal on Done stays as API defense).
//
// Choosing an agent posts through the parity endpoint
// `POST /api/tickets/{ref}/assign-agent` and RELOADS — the control reflects
// the server's `assigned_agent` after the reload, never a local toggle (the
// thin-client pattern, decision 9). "Unassigned" clears (the empty agent
// value). An assignment naming a removed registry agent has no FK (D3): the
// select falls back to showing "unassigned" while the API stays the source of
// truth. Errors surface through the shared toast channel; the assignment is
// idempotent server-side (an unchanged pick logs no second event).

interface Props {
    reference: string;
    /** The ticket's current assignment (null when unassigned). */
    assigned: string | null;
    /** The agent registry (the board page's `agents` prop). */
    agents: AgentRegistryEntry[];
}

export function AssignControl({ reference, assigned, agents }: Props) {
    const [pending, setPending] = useState(false);
    const pool = agents.filter((entry) => entry.enabled);

    const assign = async (agent: string) => {
        if (pending) {
            return;
        }
        setPending(true);
        const ok = await performAction(
            `/api/tickets/${encodeURIComponent(reference)}/assign-agent`,
            { method: 'POST', body: JSON.stringify({ agent }) },
            `Could not assign ${reference} ({status}).`,
        );
        setPending(false);
        if (ok) {
            // The server stays the source of truth: the reload re-renders the
            // control from the ticket's `assigned_agent`.
            router.reload();
        }
    };

    return (
        <select
            value={assigned ?? ''}
            onChange={(event) => assign(event.target.value)}
            disabled={pending}
            data-testid={`assign-control-${reference}`}
            aria-label={`Assign ${reference} to an agent`}
            title="Assign this ticket to a registry agent — or unassign"
            className="rounded border border-zinc-300 bg-white px-1.5 py-1 text-xs text-zinc-700 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200"
        >
            <option value="">Unassigned</option>
            {pool.map((entry) => (
                <option key={entry.name} value={entry.name}>
                    {entry.name}
                </option>
            ))}
        </select>
    );
}

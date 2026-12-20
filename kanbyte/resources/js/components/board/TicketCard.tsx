import type { DependencyEdge, TicketResource, TodoResource } from '../../types/board';
import { AgentAvatar } from './AgentAvatar';
import { HistoryDropdown } from './HistoryDropdown';
import { TodoRow } from './TodoRow';

// The ticket card (Phase F-1; task 6.2; board-ui R2 card anatomy):
//
//   - 2-line truncated agent-generated title,
//   - tag meta line (agent-generated tags — ticket-lifecycle R3),
//   - reference/dependencies element (KB-{n} + the dependency edges gating
//     the ticket's todos; the schema carries dependencies at the todo level),
//   - truncated stage summary (the agent-generated ticket description),
//   - Review link slot (board-ui R4 — F-2 fills with the review-prompt
//     channel),
//   - artifact rows with assigned-agent icons (the ticket's todos),
//   - assigned avatar (gap G4 fallback — see AgentAvatar),
//   - History dropdown (functional in F-1 — a pure read view),
//   - control SLOTS (empty marked regions F-2 fills: stage action buttons,
//     todo edit, delete X) — F-1 wires NO mutations (decision 9: every F-2
//     control will call its parity endpoint).
//
// Done card (board-ui R7 display half): shows its database id and renders NO
// footer controls at all (the interaction-side suppression is F-2).

interface Props {
    ticket: TicketResource;
    /** The ticket's artifact rows (todos), in artifact order. */
    todoItems: TodoResource[];
    /** The dependency edges gating the ticket's todos (may be empty). */
    dependencyEdges: DependencyEdge[];
}

function dependencySummary(edges: DependencyEdge[]): string {
    return edges.map((edge) => `${edge.blocked} → ${edge.target}`).join(', ');
}

export function TicketCard({ ticket, todoItems, dependencyEdges }: Props) {
    const isDone = ticket.stage === 'done';

    return (
        <article
            data-testid={`card-${ticket.reference}`}
            className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-sm dark:border-zinc-800 dark:bg-zinc-900"
        >
            {/* F-2 control slot — stage action buttons (Create Spec / Create
                Tasks / Go / Update / Brief / Green Light, board-ui R3/R5).
                Empty in F-1: the display layer wires no mutations. */}
            <div data-slot="card-header-controls" data-filled-by="F-2" />

            {/* Title: 2 lines, agent generated, truncated with "..." */}
            <h3 className="line-clamp-2 text-sm font-semibold leading-snug" title={ticket.title}>
                {ticket.title}
            </h3>

            {/* Tag meta line (agent-generated tags) */}
            {ticket.tags.length > 0 && (
                <p className="truncate text-xs text-zinc-500 dark:text-zinc-400" title={ticket.tags.join(', ')}>
                    {ticket.tags.join(', ')}
                </p>
            )}

            {/* Reference/dependencies element */}
            <p className="truncate text-xs text-zinc-500 dark:text-zinc-400">
                <span className="font-mono">{ticket.reference}</span>
                {dependencyEdges.length > 0 && (
                    <>
                        {' · '}
                        deps: {dependencySummary(dependencyEdges)}
                    </>
                )}
            </p>

            {/* Truncated stage summary (the agent-generated ticket summary) */}
            {ticket.description !== '' && (
                <p
                    className="line-clamp-4 text-xs leading-relaxed text-zinc-700 dark:text-zinc-300"
                    title={ticket.description}
                >
                    {ticket.description}
                </p>
            )}

            {/* F-2 control slot — Review link (board-ui R4: central prompt to
                the owning KanByte agent). Empty in F-1. */}
            <div data-slot="review-link" data-filled-by="F-2" />

            {/* Artifact rows (board-ui R2; artifacts-and-todos R3/R4) */}
            {todoItems.length > 0 && (
                <ul className="space-y-1.5 rounded border border-zinc-100 p-2 dark:border-zinc-800">
                    {todoItems.map((item, index) => (
                        <TodoRow key={item.id} item={item} index={index + 1} />
                    ))}
                </ul>
            )}

            <div className="mt-auto flex items-center gap-2 pt-1">
                {/* Assigned avatar (gap G4 fallback — AgentAvatar) */}
                <AgentAvatar agent={null} />
                <div className="ml-auto">
                    <HistoryDropdown reference={ticket.reference} />
                </div>
            </div>

            {isDone ? (
                /* Done card (board-ui R7): the database id is shown INSTEAD of
                   footer controls — none are rendered (display half; the
                   interaction-side enforcement is F-2). */
                <p className="border-t border-zinc-100 pt-2 text-xs text-zinc-500 dark:border-zinc-800 dark:text-zinc-400">
                    Database id:{' '}
                    <span className="font-mono font-semibold text-zinc-700 dark:text-zinc-200">#{ticket.db_id}</span>
                </p>
            ) : (
                /* F-2 control slot — footer controls (todo edit/pause popup
                   trigger + red X delete with confirmation, board-ui R3/R6).
                   Empty in F-1. */
                <div data-slot="card-footer-controls" data-filled-by="F-2" />
            )}
        </article>
    );
}

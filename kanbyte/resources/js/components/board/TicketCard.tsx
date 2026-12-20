import type { DependencyEdge, TicketResource, TodoResource } from '../../types/board';
import { ActionButton } from './ActionButton';
import { AgentAvatar } from './AgentAvatar';
import { DeleteControl } from './DeleteControl';
import { HistoryDropdown } from './HistoryDropdown';
import { PromptDialog } from './PromptDialog';
import { TodoRow } from './TodoRow';
import { WarningIcon } from './icons';

// The ticket card (Phase F-1; task 6.2; board-ui R2 card anatomy — Phase F-2
// fills the control slots):
//
//   - 2-line truncated agent-generated title,
//   - stall badge (F9; derived display state — the ticket's agent run is
//     stalled; NOT a control),
//   - tag meta line (agent-generated tags — ticket-lifecycle R3),
//   - reference/dependencies element (KB-{n} + the dependency edges gating
//     the ticket's todos; the schema carries dependencies at the todo level),
//   - truncated stage summary (the agent-generated ticket description),
//   - Review link under the summary (board-ui R4 — the review-prompt channel
//     to the owning KanByte agent; on EVERY card, see the Done-card note),
//   - artifact rows with assigned-agent icons + the todo popup (board-ui R6),
//   - assigned avatar (gap G4 fallback — see AgentAvatar),
//   - History dropdown,
//   - stage controls (board-ui R3/R5) in the header slot and the red X delete
//     with confirmation in the footer slot.
//
// Control display state (decision: the UI never pre-gates beyond what the
// payload already shows — stage/status ARE the payload):
//
//   - Green Light: Pending Brief cards only; once green-lit it disappears and
//     Create Spec appears (board-ui R5's eligibility rule).
//   - Create Spec: green-lit Brief cards (the gate's successor state).
//   - Create Tasks: Spec cards that are not closed/terminal.
//   - Go: Tasks/Review/Test cards in pending/in-progress (start/continue).
//   - Update + Brief: Tasks/Review/Test cards that are not terminal (the
//     endpoints refuse only Done/inactive — closed cards stay actionable).
//   - Red X: every non-terminal card; Done cards render NO controls.
//
// Done card (board-ui R7): NO header controls, NO footer controls, no todo
// popup triggers — the database id is shown instead. The REVIEW LINK stays
// (documented reading: R4 says "every card" and R7's text scopes to FOOTER
// controls; the Review link sits under the summary, not in the footer). Its
// endpoint refuses Done tickets (409), so a submission there surfaces the
// API's refusal through the toast channel — the API stays the source of
// truth. The read-only anatomy + History dropdown stay (Done tickets remain
// fully queryable).
//
// Every control calls its parity endpoint (decision 9); errors surface via
// the shared toast channel (lib/boardActions); success reloads the board.

interface Props {
    ticket: TicketResource;
    /** The ticket's artifact rows (todos), in artifact order. */
    todoItems: TodoResource[];
    /** The dependency edges gating the ticket's todos (may be empty). */
    dependencyEdges: DependencyEdge[];
    /** F9 stall badge: a run on this ticket is marked stalled. */
    stalled: boolean;
}

function dependencySummary(edges: DependencyEdge[]): string {
    return edges.map((edge) => `${edge.blocked} → ${edge.target}`).join(', ');
}

export function TicketCard({ ticket, todoItems, dependencyEdges, stalled }: Props) {
    const isDoneCard = ticket.stage === 'done';
    const isTerminal = isDoneCard || ticket.status === 'done';
    const isExecutable = ticket.stage === 'tasks' || ticket.stage === 'review' || ticket.stage === 'test';
    const api = (suffix: string) => `/api/tickets/${encodeURIComponent(ticket.reference)}${suffix}`;

    return (
        <article
            data-testid={`card-${ticket.reference}`}
            className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-sm dark:border-zinc-800 dark:bg-zinc-900"
        >
            {/* Stage controls (board-ui R3/R5) — the header control slot.
                Done cards render NO header controls (board-ui R7). */}
            {!isDoneCard && (
                <div data-slot="card-header-controls" className="flex flex-wrap items-center gap-1.5">
                    {ticket.stage === 'brief' && ticket.status === 'pending' && (
                        <ActionButton
                            label="Green Light"
                            tone="green"
                            endpoint={api('/green-light')}
                            pendingLabel="Green-lighting…"
                            title="Emit the human green light — the card becomes eligible for Create Spec"
                        />
                    )}
                    {ticket.stage === 'brief' && ticket.status === 'green-lit' && (
                        <ActionButton
                            label="Create Spec"
                            endpoint={api('/create-spec')}
                            pendingLabel="Creating…"
                            title="Generate the Spec ticket and close this Brief"
                        />
                    )}
                    {ticket.stage === 'spec' && !isTerminal && ticket.status !== 'closed' && (
                        <ActionButton
                            label="Create Tasks"
                            endpoint={api('/create-tasks')}
                            pendingLabel="Creating…"
                            title="Generate the Tasks ticket and close this Spec"
                        />
                    )}
                    {isExecutable && !isTerminal && (
                        <>
                            {(ticket.status === 'pending' || ticket.status === 'in-progress') && (
                                <ActionButton
                                    label="Go"
                                    endpoint={api('/go')}
                                    pendingLabel="Starting…"
                                    title="Start or continue this stage's execution"
                                />
                            )}
                            <PromptDialog
                                label="Update"
                                heading="Update — prompt to the executing agent"
                                placeholder="What should the executing agent change or do next?"
                                endpoint={api('/update-prompt')}
                                bodyKey="message"
                                submitLabel="Send update"
                            />
                            <PromptDialog
                                label="Brief"
                                heading="Brief action — restart from learnings"
                                placeholder="Everything learned so far — it seeds the new Brief ticket."
                                endpoint={api('/brief-restart')}
                                bodyKey="learnings"
                                submitLabel="Restart from learnings"
                            />
                        </>
                    )}
                </div>
            )}

            {/* Title: 2 lines, agent generated, truncated with "..." */}
            <h3 className="line-clamp-2 text-sm font-semibold leading-snug" title={ticket.title}>
                {ticket.title}
            </h3>

            {/* Stall badge (F9; agent-integration R6): derived display state —
                the ticket's agent run is stalled (the supervisor is
                recovering it). Read-only; shown on any card. */}
            {stalled && (
                <p
                    data-testid={`stall-badge-${ticket.reference}`}
                    className="inline-flex w-fit items-center gap-1 rounded-full bg-amber-100 px-2 py-0.5 text-[10px] font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-300"
                    title="The agent run on this ticket has stopped heartbeating — the supervisor sweep marked it stalled and is recovering it."
                >
                    <WarningIcon />
                    Run stalled
                </p>
            )}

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

            {/* Review link (board-ui R4) — the review-prompt channel to the
                owning KanByte agent, under the summary, on EVERY card
                (documented Done-card reading: R7 scopes to footer controls).
                Done submissions are refused by the API (409) — surfaced via
                the toast channel. */}
            <div data-slot="review-link">
                <PromptDialog
                    label="Review"
                    triggerClassName="inline-flex items-center rounded text-xs font-medium text-blue-600 hover:underline dark:text-blue-400"
                    heading="Review prompt — to the owning KanByte agent"
                    placeholder="What should the owning agent review or edit on this ticket?"
                    endpoint={api('/review-prompt')}
                    bodyKey="message"
                    submitLabel="Send review prompt"
                />
            </div>

            {/* Artifact rows (board-ui R2; artifacts-and-todos R3/R4) — the
                todo popup triggers live on the in-progress/paused rows
                (board-ui R6); Done cards render display-only rows. */}
            {todoItems.length > 0 && (
                <ul className="space-y-1.5 rounded border border-zinc-100 p-2 dark:border-zinc-800">
                    {todoItems.map((item, index) => (
                        <TodoRow key={item.id} item={item} index={index + 1} canAction={!isTerminal} />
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

            {isDoneCard ? (
                /* Done card (board-ui R7): the database id is shown INSTEAD
                   of footer controls — none are rendered. */
                <p className="border-t border-zinc-100 pt-2 text-xs text-zinc-500 dark:border-zinc-800 dark:text-zinc-400">
                    Database id:{' '}
                    <span className="font-mono font-semibold text-zinc-700 dark:text-zinc-200">#{ticket.db_id}</span>
                </p>
            ) : (
                /* Footer control slot: the red X delete with its confirmation
                   popup (board-ui R3). Dismissing the popup makes no call and
                   emits no event. */
                <div
                    data-slot="card-footer-controls"
                    className="flex items-center justify-end border-t border-zinc-100 pt-2 dark:border-zinc-800"
                >
                    <DeleteControl reference={ticket.reference} />
                </div>
            )}
        </article>
    );
}

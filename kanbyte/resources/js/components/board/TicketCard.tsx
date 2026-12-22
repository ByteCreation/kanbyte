import type { AgentRegistryEntry, DependencyEdge, RunSummary, TicketResource, TodoResource } from '../../types/board';
import { ActionButton } from './ActionButton';
import { AgentAvatar } from './AgentAvatar';
import { AssignControl } from './AssignControl';
import { DeleteControl } from './DeleteControl';
import { HistoryDropdown } from './HistoryDropdown';
import { LaunchControl } from './LaunchControl';
import { PromptDialog } from './PromptDialog';
import { TodoRow } from './TodoRow';
import { WarningIcon } from './icons';

// The ticket card (Phase F-1; task 6.2; board-ui R2 card anatomy — Phase F-2
// fills the control slot):
//
//   - 2-line truncated agent-generated title,
//   - stall badge (F9; derived display state — the ticket's agent run is
//     stalled; NOT a control),
//   - tag meta line (agent-generated tags — ticket-lifecycle R3),
//   - reference/dependencies element (KB-{n} + the dependency edges gating
//     the ticket's todos; the schema carries dependencies at the todo level),
//   - truncated stage summary (the agent-generated ticket description),
//   - artifact rows with assigned-agent icons, the wireframe's expand
//     chevron (client-only todo-detail expansion), and the todo popup
//     (board-ui R6),
//   - assigned avatar (gap G4 CLOSED — add-agent-registry D6: the avatar
//     resolves the assigned agent's registry icon by name; unknown/unassigned
//     keep the documented fallback — see AgentAvatar),
//   - History dropdown,
//   - the Assign control (add-agent-registry; board-ui — the enabled agents +
//     "unassigned" dropdown, footer control row; Done cards render none),
//   - stage controls (board-ui R3/R5), the Review button (board-ui R4 —
//     the review-prompt channel to the owning KanByte agent), the red X
//     delete with confirmation, and the launch menu (add-session-recovery
//     D6 — the session management rocket) sharing the footer control slot —
//     one row: the Assign control first, then the launch menu, then the
//     stage controls grouped together, then Review, then the X.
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
// Done card (board-ui R7): NO controls at all — the footer control slot is
// not rendered, no todo popup triggers, NO Review control anywhere (the
// Review button IS a footer control, so R7's prohibition covers it; the
// superseded "Review link stays on Done" reading is retired — the endpoint's
// 409 refusal on Done remains the API's defense, not a UI affordance). The
// database id is shown instead. The read-only anatomy (artifact rows with
// their client-only chevrons) + History dropdown stay (Done tickets remain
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
    /** The agent registry (the board page's `agents` prop, single fetch):
     * the Assign control's enabled pool + the card/todo avatars' icon source
     * (add-agent-registry; gap G4 closure). */
    agents: AgentRegistryEntry[];
    /** The ticket's run summaries (add-session-recovery D6; owning run
     * first) — the launch menu's per-run lines. */
    runs: RunSummary[];
    /** The single global OpenCode endpoint — the launch menu's read-only
     * display (D7). */
    opencodeApiUrl: string;
    /** The global default model (the pin chain's last explicit tier) — a
     * restart model choice. */
    opencodeModel: string | null;
}

function dependencySummary(edges: DependencyEdge[]): string {
    return edges.map((edge) => `${edge.blocked} → ${edge.target}`).join(', ');
}

export function TicketCard({
    ticket,
    todoItems,
    dependencyEdges,
    stalled,
    agents,
    runs,
    opencodeApiUrl,
    opencodeModel,
}: Props) {
    const isDoneCard = ticket.stage === 'done';
    const isTerminal = isDoneCard || ticket.status === 'done';
    const isExecutable = ticket.stage === 'tasks' || ticket.stage === 'review' || ticket.stage === 'test';
    const api = (suffix: string) => `/api/tickets/${encodeURIComponent(ticket.reference)}${suffix}`;

    return (
        <article
            data-testid={`card-${ticket.reference}`}
            className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-3 shadow-sm dark:border-zinc-800 dark:bg-zinc-900"
        >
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

            {/* Artifact rows (board-ui R2; artifacts-and-todos R3/R4) — the
                todo popup lives on the in-progress rows (board-ui R6), the
                paused row's pause icon is the one-press resume control;
                every row carries the wireframe's expand chevron (client-only
                todo-detail expansion); Done cards render display-only rows. */}
            {todoItems.length > 0 && (
                <ul className="space-y-1.5 rounded border border-zinc-100 p-2 dark:border-zinc-800">
                    {todoItems.map((item, index) => (
                        <TodoRow key={item.id} item={item} index={index + 1} canAction={!isTerminal} agents={agents} />
                    ))}
                </ul>
            )}

            <div className="mt-auto flex items-center gap-2 pt-1">
                {/* Assigned avatar (gap G4 closed — add-agent-registry D6):
                    the assigned registry agent's icon by name; unassigned /
                    unknown names keep the documented fallback. */}
                <AgentAvatar agent={ticket.assigned_agent} agents={agents} />
                {ticket.assigned_agent !== null && (
                    <span
                        className="max-w-28 truncate text-[10px] text-zinc-500 dark:text-zinc-400"
                        title={ticket.assigned_agent}
                    >
                        {ticket.assigned_agent}
                    </span>
                )}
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
                /* Footer control slot: the Assign control (add-agent-registry
                   — the enabled agents + "unassigned" dropdown), then the
                   launch menu (add-session-recovery D6 — the session
                   management rocket: reconnect / restart / model choice),
                   then the stage controls (board-ui R3/R5) grouped together,
                   then the Review button (board-ui R4), then the red X delete
                   with its confirmation popup (board-ui R3). Dismissing the
                   popup makes no call and emits no event. */
                <div
                    data-slot="card-footer-controls"
                    className="flex flex-wrap items-center justify-end gap-1.5 border-t border-zinc-100 pt-2 dark:border-zinc-800"
                >
                    <AssignControl reference={ticket.reference} assigned={ticket.assigned_agent} agents={agents} />
                    <LaunchControl
                        reference={ticket.reference}
                        runs={runs}
                        agents={agents}
                        opencodeApiUrl={opencodeApiUrl}
                        opencodeModel={opencodeModel}
                    />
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
                    {/* Review (board-ui R4): the review-prompt channel to the
                        owning KanByte agent — a footer-row button on every
                        card that renders a footer (all non-Done cards; the
                        link-under-summary placement is superseded). Done
                        cards render no Review control (R7); the endpoint's
                        409 refusal on Done stays as API defense. */}
                    <PromptDialog
                        label="Review"
                        heading="Review prompt — to the owning KanByte agent"
                        placeholder="What should the owning agent review or edit on this ticket?"
                        endpoint={api('/review-prompt')}
                        bodyKey="message"
                        submitLabel="Send review prompt"
                    />
                    <DeleteControl reference={ticket.reference} />
                </div>
            )}
        </article>
    );
}

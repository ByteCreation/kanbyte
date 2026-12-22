import type {
    AgentRegistryEntry,
    BoardColumn as BoardColumnData,
    DependencyEdge,
    RunSummary,
    Stage,
    TicketResource,
    TodoResource,
} from '../../types/board';
import { TicketCard } from './TicketCard';

// One stage column of the board (board-ui R1): the stage heading (the
// pipeline order comes from the server — Brief, Spec, Tasks, Review, Test,
// Done, per overall.drawio) + its ticket cards. Empty columns still render
// (stable columns — the board handler's empty-column contract).

interface Props {
    column: BoardColumnData;
    /** All tickets' todos, keyed by ticket reference. */
    todos: Record<string, TodoResource[]>;
    /** All tickets' dependency edges, keyed by ticket reference. */
    dependencies: Record<string, DependencyEdge[]>;
    /** F9 stall badge: tickets whose agent run is stalled. */
    stalledTickets: string[];
    /** The agent registry (the board page's `agents` prop, single fetch):
     * the Assign control's pool + the avatars' icon source. */
    agents: AgentRegistryEntry[];
    /** All tickets' run summaries (add-session-recovery D6), keyed by ticket
     * reference — the launch menu's per-run lines. */
    runs: Record<string, RunSummary[]>;
    /** The single global OpenCode endpoint — the launch menu's read-only
     * display (D7). */
    opencodeApiUrl: string;
    /** The global default model (the pin chain's last explicit tier). */
    opencodeModel: string | null;
}

const STAGE_LABELS: Record<Stage, string> = {
    brief: 'Brief',
    spec: 'Spec',
    tasks: 'Tasks',
    review: 'Review',
    test: 'Test',
    done: 'Done',
};

function columnTicketsLabel(tickets: TicketResource[]): string {
    return `${tickets.length} ${tickets.length === 1 ? 'ticket' : 'tickets'}`;
}

export function BoardColumn({
    column,
    todos,
    dependencies,
    stalledTickets,
    agents,
    runs,
    opencodeApiUrl,
    opencodeModel,
}: Props) {
    return (
        <section aria-label={`${STAGE_LABELS[column.stage]} column`} className="flex w-80 shrink-0 flex-col gap-3">
            <header className="flex items-baseline gap-2">
                <h2 className="text-base font-semibold">{STAGE_LABELS[column.stage]}</h2>
                <span className="text-xs text-zinc-400">{columnTicketsLabel(column.tickets)}</span>
            </header>
            <div className="flex flex-col gap-3">
                {column.tickets.map((ticket) => (
                    <TicketCard
                        key={ticket.reference}
                        ticket={ticket}
                        todoItems={todos[ticket.reference] ?? []}
                        dependencyEdges={dependencies[ticket.reference] ?? []}
                        stalled={stalledTickets.includes(ticket.reference)}
                        agents={agents}
                        runs={runs[ticket.reference] ?? []}
                        opencodeApiUrl={opencodeApiUrl}
                        opencodeModel={opencodeModel}
                    />
                ))}
            </div>
        </section>
    );
}

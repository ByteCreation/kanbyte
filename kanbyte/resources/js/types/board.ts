// The Board page's wire types — the JSON shapes the Rust handlers send
// (design decision 13: the UI never imports backend types; props are JSON).
// The shapes mirror `src/http/handlers/serializers.rs` (ticket/todo/event
// resources) and the board page handler's assembled props.

export type Stage = 'brief' | 'spec' | 'tasks' | 'review' | 'test' | 'done';

export type TicketStatus = 'pending' | 'green-lit' | 'in-progress' | 'closed' | 'done' | 'inactive';

/** A ticket resource — `GET /api/board` / `GET /api/tickets/{reference}`. */
export interface TicketResource {
    db_id: number;
    reference: string;
    title: string;
    description: string;
    stage: Stage;
    status: TicketStatus;
    tags: string[];
    /** The assigned registry agent's name (add-agent-registry), or null when
     * unassigned. No FK — a removed name degrades to the documented fallback. */
    assigned_agent: string | null;
}

/** One agent registry entry (add-agent-registry) — the board page's and the
 * settings page's `agents` prop (single fetch; `GET /api/agents` serves the
 * same shape). The card Assign dropdown lists the ENABLED names; the card
 * avatar resolves each ticket's `assigned_agent` icon from the same list. */
export interface AgentRegistryEntry {
    /** The unique assignment key. */
    name: string;
    /** The role label (required, non-empty). */
    role: string;
    /** The optional `providerID/modelID` pin (the Go-time chain's first
     * tier); null when unset. */
    model: string | null;
    /** The optional icon source: a glyph key or an image URL; null when
     * unset (the avatar falls back to initials). */
    icon: string | null;
    /** Pool membership — the Assign dropdown / default-assigned options
     * filter to the enabled entries. */
    enabled: boolean;
}

/** One stage column of the board (the board prop's entries). */
export interface BoardColumn {
    stage: Stage;
    tickets: TicketResource[];
}

export type TodoStatus = 'future' | 'in-progress' | 'complete' | 'paused' | 'record-only';

/** A todo resource — the card's artifact rows (`GET /api/todos`). */
export interface TodoResource {
    db_id: number;
    id: string;
    status: TodoStatus;
    /** The todo's own content (add-todo-creation): the builder-generated
     * task text or a blocker note recorded mid-flight; null when the todo
     * carries no description yet. */
    description: string | null;
    assigned_agent: string | null;
    artifact_id: number;
    ticket_reference: string | null;
    lineage_todo_id: string | null;
}

/** One dependency edge gating a todo (board page `dependencies` prop). */
export interface DependencyEdge {
    /** The blocked todo's id (`todo-{n}`). */
    blocked: string;
    /** The prerequisite: a todo id or a ticket reference. */
    target: string;
}

/** One event-log row — the SSE frame payload + History timeline entries. */
export interface EventRow {
    seq: number;
    kind: string;
    stage: string | null;
    actor: string;
    detail: string;
    occurred_at: string;
}

/** `GET /api/tickets/{reference}/history` — the History dropdown's source. */
export interface HistoryResponse {
    history: {
        ticket: TicketResource;
        database_id: number;
        events: EventRow[];
    };
}

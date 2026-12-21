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

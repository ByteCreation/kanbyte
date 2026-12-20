// The dual-path contract harness — the UI-leg counterpart of
// `tests/contract/parity.rs` (Phase G4; task 5.4 completion; api-parity R2).
//
// The Playwright leg cannot import the Rust module, so the CONTRACT — the
// pinned normalization rules in docs/parity-matrix.md ("Contract harness") —
// is reimplemented here against the SAME parity endpoints: the UI path drives
// the browser; the API path drives the endpoints with a scoped token.
//
// The rules (mirrored one-for-one from tests/contract/parity.rs):
//
// 1. References normalized: every `KB-{n}` → `<REF>`, every `todo-{n}` →
//    `<TODO>`, replacement DESCENDING (no stray digits). Two equivalent chains
//    mint different references, so state and events are compared normalized.
// 2. Event frames: `(kind, stage, normalized detail)` — the actor is EXCLUDED
//    from the frame and checked separately.
// 3. State snapshots: ticket (stage, status, normalized title/description,
//    tags) + todo (status, assigned agent, lineage) compared in chain order.
// 4. The assertion: identical frame sequences AND side A recorded exactly
//    `human-UI` on every event while side B recorded exactly its agent channel.
//
// One documented widening: the Rust module guards its replacement loop at
// MAX_ORDINAL = 40 (its per-test chains stay far below that). The e2e suite
// accumulates references and todo ids across the WHOLE run (one worker, one
// shared throwaway database), so the guard is widened to 9999 — the
// descending-replacement algorithm and its semantics are unchanged.
import { expect, type APIRequestContext } from '@playwright/test';

import { apiGet, type EventRow, type TicketResource, type TodoResource } from './api';

const MAX_ORDINAL = 9999;

/** Rule 1 — replaces every `KB-{n}` with `<REF>` and every `todo-{n}` with
 *  `<TODO>`, descending so KB-20/KB-40 are replaced before KB-2/KB-4. */
export function normalizeRefs(text: string): string {
    let normalized = text;
    for (let ordinal = MAX_ORDINAL; ordinal >= 1; ordinal -= 1) {
        normalized = normalized.replaceAll(`KB-${ordinal}`, '<REF>');
        normalized = normalized.replaceAll(`todo-${ordinal}`, '<TODO>');
    }
    return normalized;
}

/** Rule 2 — one event frame: kind + stage + normalized detail. The actor is
 *  deliberately NOT part of the frame; it is the one field allowed to differ. */
export interface EventFrame {
    kind: string;
    stage: string | null;
    detail: string;
}

export function toFrames(events: EventRow[]): EventFrame[] {
    return events.map((event) => ({ kind: event.kind, stage: event.stage, detail: normalizeRefs(event.detail) }));
}

/** The chain's events: every event belonging to one of the chain's ticket
 *  references, in global append order. The cargo harness filters the whole
 *  log; this leg merges the chain's per-ticket histories and sorts by seq —
 *  each event row belongs to exactly one ticket, so the two are equal. */
export async function chainEvents(
    request: APIRequestContext,
    references: string[],
    token?: string,
): Promise<EventRow[]> {
    const all: EventRow[] = [];
    for (const reference of references) {
        const body = await apiGet<{ history: { events: EventRow[] } }>(
            request,
            `/api/tickets/${reference}/history`,
            token,
        );
        all.push(...body.history.events);
    }
    all.sort((a, b) => a.seq - b.seq);
    return all;
}

/** Rule 3 — one ticket's normalized state snapshot (references normalized;
 *  tags are agent-generated words, compared as-is). */
export interface TicketSnapshot {
    stage: string;
    status: string;
    title: string;
    description: string;
    tags: string[];
}

/** The ticket snapshots of the given references, in chain order. */
export async function ticketSnapshots(
    request: APIRequestContext,
    references: string[],
    token?: string,
): Promise<TicketSnapshot[]> {
    const snapshots: TicketSnapshot[] = [];
    for (const reference of references) {
        const body = await apiGet<{ ticket: TicketResource }>(request, `/api/tickets/${reference}`, token);
        const ticket = body.ticket;
        snapshots.push({
            stage: ticket.stage,
            status: ticket.status,
            title: normalizeRefs(ticket.title),
            description: normalizeRefs(ticket.description),
            tags: ticket.tags,
        });
    }
    return snapshots;
}

/** Rule 3 — one todo's normalized state snapshot (the lineage pointer is a
 *  todo id — normalized like every other reference). */
export interface TodoSnapshot {
    status: string;
    assignedAgent: string | null;
    lineageTodoId: string | null;
}

/** The todo snapshots of the given todo ids, in the given order. */
export async function todoSnapshots(
    request: APIRequestContext,
    todoIds: string[],
    token?: string,
): Promise<TodoSnapshot[]> {
    const body = await apiGet<{ todos: TodoResource[] }>(request, '/api/todos', token);
    return todoIds.map((id) => {
        const todo = body.todos.find((item) => item.id === id);
        if (todo === undefined) {
            throw new Error(`todo ${id} does not exist`);
        }
        return {
            status: todo.status,
            assignedAgent: todo.assigned_agent,
            lineageTodoId: todo.lineage_todo_id === null ? null : normalizeRefs(todo.lineage_todo_id),
        };
    });
}

/** Rule 4 — the dual-path assertion (api-parity R2): the two event sequences
 *  are identical in shape — kind, stage, normalized detail — AND differ ONLY
 *  in the recorded actor. */
export function assertDualPathParity(sideA: EventRow[], actorA: string, sideB: EventRow[], actorB: string): void {
    expect(
        toFrames(sideA),
        'dual-path contract violated: the event-log shapes differ',
    ).toEqual(toFrames(sideB));
    const wrongA = sideA.filter((event) => event.actor !== actorA);
    expect(wrongA, `dual-path contract violated: side A events do not all record ${actorA}`).toHaveLength(0);
    const wrongB = sideB.filter((event) => event.actor !== actorB);
    expect(wrongB, `dual-path contract violated: side B events do not all record ${actorB}`).toHaveLength(0);
}
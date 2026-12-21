// The dual-path contract pilots (Phase G4; task 5.4's UI-path leg; api-parity
// R2's two pinned scenarios): the stage trigger and the todo pause via BOTH
// paths on equivalent state — identical resulting state + identical
// event-log shape, only the recorded actor differing.
//
// The contract (normalization rules 1–4) is reimplemented in helpers/parity.ts
// from docs/parity-matrix.md ("Contract harness") — the Rust module
// tests/contract/parity.rs is the reference implementation both legs share.
// Side A drives the BROWSER (the UI path); side B drives the SAME endpoints
// with a scoped token (the agent API path). No mocked backend on either leg.
import { expect, test } from '@playwright/test';

import { apiPost, type TicketResource } from './helpers/api';
import { assertDualPathParity, chainEvents, ticketSnapshots, todoSnapshots, toFrames } from './helpers/parity';
import {
    clickControl,
    createBriefViaDialog,
    driveToStartedTasks,
    issueScopedToken,
    seedTodos,
    uniqueTitle,
} from './helpers/fixtures';

// The pilot tokens carry tickets:read ON TOP of the write scopes: the cargo
// harness reads the event log directly (EventLogService), while this leg
// fetches the chains' histories/snapshots over HTTP — the READ scope is
// test-infrastructure for the comparison, not part of the contract (the
// contract is the recorded ACTOR on the events, checked per side below).
const PILOT_SCOPES = ['tickets:read', 'tickets:write', 'pipeline:trigger'];

test('contract: the stage trigger via both paths differs only in actor (api-parity R2)', async ({ page, request }) => {
    const title = uniqueTitle('parity stage trigger');
    const token = await issueScopedToken(request, 'contract-agent', [...PILOT_SCOPES, 'actor:kanbyte-agent']);

    // Chain A — the UI path (the browser): the opening Brief through the board
    // dialog, the gate through the Green Light control, the stage trigger
    // through the Create Spec control.
    const briefA = await createBriefViaDialog(page, title, 'the dual-path contract pilot');
    const cardA = page.getByTestId(`card-${briefA}`);
    await cardA.getByRole('button', { name: 'Green Light', exact: true }).click();
    await expect(cardA.getByRole('button', { name: 'Create Spec', exact: true })).toBeVisible();
    const specA = await clickControl<{ ticket: TicketResource }>(
        page,
        cardA.getByRole('button', { name: 'Create Spec', exact: true }),
        /\/create-spec$/,
    );
    expect(specA.ticket.stage).toBe('spec');

    // Chain B — the API path (scoped token ⇒ KanByte agent) on equivalent
    // state: identical input, different minted references.
    const briefB = await apiPost<{ ticket: TicketResource }>(
        request,
        '/api/tickets',
        { title, description: 'the dual-path contract pilot' },
        token,
    );
    await apiPost(request, `/api/tickets/${briefB.ticket.reference}/green-light`, undefined, token);
    const specB = await apiPost<{ ticket: TicketResource }>(
        request,
        `/api/tickets/${briefB.ticket.reference}/create-spec`,
        undefined,
        token,
    );
    expect(specB.ticket.stage).toBe('spec');

    // Rule 3 — identical resulting state (references normalized).
    expect(
        await ticketSnapshots(request, [briefA, specA.ticket.reference]),
        'the stage trigger produced different state on the two paths',
    ).toEqual(await ticketSnapshots(request, [briefB.ticket.reference, specB.ticket.reference]));

    // Rule 4 — identical event-log shape; side A all human-UI, side B all its
    // agent channel; the kind shape pinned (cargo pilot 1's pin).
    const eventsA = await chainEvents(request, [briefA, specA.ticket.reference]);
    const eventsB = await chainEvents(request, [briefB.ticket.reference, specB.ticket.reference], token);
    assertDualPathParity(eventsA, 'human-UI', eventsB, 'KanByte agent');
    expect(eventsA.map((event) => event.kind)).toEqual([
        'ticket_created',
        'human_green_light',
        'stage_triggered',
        'ticket_created',
        'ticket_closed',
    ]);
});

test('contract: the todo pause via both paths differs only in actor (api-parity R2)', async ({ page, request }) => {
    const title = uniqueTitle('parity todo pause');
    const token = await issueScopedToken(request, 'contract-agent', [
        ...PILOT_SCOPES,
        'todos:write',
        'actor:kanbyte-agent',
    ]);

    // Equivalent-state pre-state: the chain Brief → Spec → Tasks on BOTH sides
    // through the parity endpoints (side A untokenized ⇒ HumanUi, side B
    // tokenized), execution started (go). Todos are agent-minted (no API
    // create-todo path) — seeded through e2e/seed.mjs on both sides, already
    // in-progress (the popup lives on in-progress rows, board-ui R6).
    const chainA = await driveToStartedTasks(request, title);
    const chainB = await driveToStartedTasks(request, title, token);
    const { todoIds: todosA } = seedTodos(chainA.tasksReference, {
        count: 1,
        statuses: ['in-progress'],
        agent: 'Executor One',
    });
    const { todoIds: todosB } = seedTodos(chainB.tasksReference, {
        count: 1,
        statuses: ['in-progress'],
        agent: 'Executor One',
    });
    const [todoA] = todosA;
    const [todoB] = todosB;
    const chainARefs = [chainA.briefReference, chainA.specReference, chainA.tasksReference];
    const chainBRefs = [chainB.briefReference, chainB.specReference, chainB.tasksReference];

    // THE TODO PAUSE via both channels: side A through the todo popup (the
    // browser), side B through the endpoint with the token.
    await page.goto('/');
    const rowA = page.getByTestId(`card-${chainA.tasksReference}`).getByTestId(`todo-row-${todoA}`);
    await expect(rowA).toBeVisible();
    await rowA.getByRole('button', { name: `Edit todo ${todoA}`, exact: true }).click();
    await clickControl(page, rowA.getByRole('button', { name: 'Pause this todo', exact: true }), /\/pause$/);
    await apiPost(request, `/api/todos/${todoB}/pause`, undefined, token);

    // Rule 3 — identical resulting state: the paused todos AND the whole
    // chains' ticket snapshots match modulo references (normalized).
    expect(await todoSnapshots(request, [todoA]), 'the pause produced different todo state on the two paths').toEqual(
        await todoSnapshots(request, [todoB]),
    );
    expect(await ticketSnapshots(request, chainARefs), 'the pause pilot chains diverged in ticket state').toEqual(
        await ticketSnapshots(request, chainBRefs),
    );

    // Rule 4 — identical event-log shape over the full chains, only the actor
    // differing; the pause event pinned (cargo pilot 2's pin).
    const eventsA = await chainEvents(request, chainARefs);
    const eventsB = await chainEvents(request, chainBRefs, token);
    assertDualPathParity(eventsA, 'human-UI', eventsB, 'KanByte agent');
    expect(toFrames(eventsA).some((frame) => frame.kind === 'paused')).toBeTruthy();

    // The board-ui R6 scenario completes with resume on both channels —
    // parity holds after it too (one more event per chain). Side A: the
    // pause icon IS the resume control (the second press). Side B: the
    // endpoint with the token.
    await expect(rowA.getByRole('button', { name: `Resume todo ${todoA}`, exact: true })).toBeVisible();
    await clickControl(page, rowA.getByRole('button', { name: `Resume todo ${todoA}`, exact: true }), /\/resume$/);
    await apiPost(request, `/api/todos/${todoB}/resume`, undefined, token);

    expect(await todoSnapshots(request, [todoA]), 'the resume produced different todo state on the two paths').toEqual(
        await todoSnapshots(request, [todoB]),
    );
    assertDualPathParity(
        await chainEvents(request, chainARefs),
        'human-UI',
        await chainEvents(request, chainBRefs, token),
        'KanByte agent',
    );
});

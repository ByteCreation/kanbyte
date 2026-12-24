// Stage-control click-throughs (Phase G4; checklist rows 14–21, 28): Green
// Light, Create Spec, Create Tasks, Go, Update, Brief action, red X delete
// with confirmation, the Review button (footer row — fix-board-control-gaps),
// and the one toast error channel.
// Against the app AS SERVED, no mocked backend.
import { expect, test, type APIRequestContext } from '@playwright/test';

import { apiGet, apiPost, type EventRow, type TicketResource } from './helpers/api';
import { clickControl, createBriefViaDialog, driveToStartedTasks, uniqueTitle } from './helpers/fixtures';

async function historyKinds(request: APIRequestContext, reference: string): Promise<string[]> {
    const body = await apiGet<{ history: { events: EventRow[] } }>(request, `/api/tickets/${reference}/history`);
    return body.history.events.map((event) => event.kind);
}

test('green light appears on a pending Brief, disappears once green-lit, Create Spec is then offered (rows 14, 15)', async ({
    page,
    request,
}) => {
    const title = uniqueTitle('green light');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the green-light gate fixture',
    });
    const reference = created.ticket.reference;

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // A pending Brief offers Green Light — NOT Create Spec (the R5 gate).
    await expect(card.getByRole('button', { name: 'Green Light', exact: true })).toBeVisible();
    await expect(card.getByRole('button', { name: 'Create Spec', exact: true })).toHaveCount(0);

    await clickControl(page, card.getByRole('button', { name: 'Green Light', exact: true }), /\/green-light$/);

    // The swap comes from the server's status after reload (never a local
    // toggle): green light disappears, Create Spec appears.
    await expect(card.getByRole('button', { name: 'Green Light', exact: true })).toHaveCount(0);
    await expect(card.getByRole('button', { name: 'Create Spec', exact: true })).toBeVisible();

    // The gate event is recorded with the human-UI actor.
    const kinds = await historyKinds(request, reference);
    expect(kinds).toContain('human_green_light');
});

test('create spec advances the ticket to the Spec stage IN PLACE (row 15)', async ({ page }) => {
    const title = uniqueTitle('create spec');
    const reference = await createBriefViaDialog(page, title, 'the create-spec fixture');

    const card = page.getByTestId(`card-${reference}`);
    await expect(card.getByRole('button', { name: 'Green Light', exact: true })).toBeVisible();
    await card.getByRole('button', { name: 'Green Light', exact: true }).click();
    await expect(card.getByRole('button', { name: 'Create Spec', exact: true })).toBeVisible();

    const body = await clickControl<{ ticket: TicketResource }>(
        page,
        card.getByRole('button', { name: 'Create Spec', exact: true }),
        /\/create-spec$/,
    );
    // The SAME ticket advances — the reference never changes.
    expect(body.ticket.reference).toBe(reference);
    expect(body.ticket.stage).toBe('spec');
    expect(body.ticket.status).toBe('pending');

    // The card moved columns (the board groups by stage — the one ticket's
    // trail collapses into one moving card).
    await expect(page.locator('section[aria-label="Spec column"]').getByTestId(`card-${reference}`)).toBeVisible();
});

test('create tasks and go drive the tasks stage from the board (rows 16, 17)', async ({ page, request }) => {
    const title = uniqueTitle('stage controls');
    const reference = await createBriefViaDialog(page, title, 'the stage-controls fixture');

    // Brief → green-lit → Spec — all on the ONE ticket.
    const briefCard = page.getByTestId(`card-${reference}`);
    await briefCard.getByRole('button', { name: 'Green Light', exact: true }).click();
    const specBody = await clickControl<{ ticket: TicketResource }>(
        page,
        briefCard.getByRole('button', { name: 'Create Spec', exact: true }),
        /\/create-spec$/,
    );
    expect(specBody.ticket.reference).toBe(reference);

    // The same card (now in the Spec column) offers Create Tasks.
    const specCard = page.getByTestId(`card-${reference}`);
    await expect(specCard.getByRole('button', { name: 'Create Tasks', exact: true })).toBeVisible();
    const tasksBody = await clickControl<{ ticket: TicketResource }>(
        page,
        specCard.getByRole('button', { name: 'Create Tasks', exact: true }),
        /\/create-tasks$/,
    );
    expect(tasksBody.ticket.reference).toBe(reference);
    expect(tasksBody.ticket.stage).toBe('tasks');
    expect(tasksBody.ticket.status).toBe('pending');

    // The pending Tasks card offers Go; clicking starts execution (in-progress).
    const tasksCard = page.getByTestId(`card-${reference}`);
    await expect(tasksCard.getByRole('button', { name: 'Go', exact: true })).toBeVisible();
    await clickControl(page, tasksCard.getByRole('button', { name: 'Go', exact: true }), /\/go$/);
    const tasks = await apiGet<{ ticket: TicketResource }>(request, `/api/tickets/${reference}`);
    expect(tasks.ticket.status).toBe('in-progress');
});

test('the Update control prompts the executing agent and logs the message (row 18)', async ({ page, request }) => {
    const { reference } = await driveToStartedTasks(request, uniqueTitle('update'));
    const message = 'wrap the migration in a transaction';

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    await card.getByRole('button', { name: 'Update', exact: true }).click();
    await card.getByPlaceholder('What should the executing agent change or do next?').fill(message);
    await clickControl(page, card.getByRole('button', { name: 'Send update', exact: true }), /\/update-prompt$/);

    // The channel is event-only: the update-specific detail on the ticket.
    const body = await apiGet<{ history: { events: EventRow[] } }>(request, `/api/tickets/${reference}/history`);
    const injected = body.history.events.find((event) => event.kind === 'message_injected');
    expect(injected, 'the update prompt logged no message_injected event').toBeDefined();
    expect(injected?.detail).toBe(`update prompt to the executing agent: ${message}`);
    expect(injected?.actor).toBe('human-UI');
});

test('the Brief action resets the ticket to Brief from learnings (row 19)', async ({ page, request }) => {
    const title = uniqueTitle('brief action');
    const { reference } = await driveToStartedTasks(request, title);

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    await card.getByRole('button', { name: 'Brief', exact: true }).click();
    await card
        .getByPlaceholder('Everything learned so far — it seeds a fresh Brief version on this ticket.')
        .fill('the executor must seed the stage prompts first');
    const body = await clickControl<{ ticket: TicketResource }>(
        page,
        card.getByRole('button', { name: 'Restart from learnings', exact: true }),
        /\/brief-restart$/,
    );
    // The SAME ticket resets — reference, title preserved; no new ticket.
    expect(body.ticket.reference).toBe(reference);
    expect(body.ticket.stage).toBe('brief');
    expect(body.ticket.status).toBe('pending');
    expect(body.ticket.title).toBe(title);

    // The reset card renders in the Brief column, and the FULL history is
    // preserved on the one reference (the reset appends, never erases).
    await expect(page.locator('section[aria-label="Brief column"]').getByTestId(`card-${reference}`)).toBeVisible();
    const kinds = await historyKinds(request, reference);
    expect(kinds).toContain('stage_triggered');
    expect(kinds).toContain('ticket_created');
});

test('the Review button on the footer row prompts the owning KanByte agent (row 21)', async ({ page, request }) => {
    const title = uniqueTitle('review button');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the review-button fixture',
    });
    const reference = created.ticket.reference;

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // The Review button sits on the footer control row (the same row as the
    // stage controls + the red X — fix-board-control-gaps superseded the
    // link-under-summary placement).
    const footer = card.locator('[data-slot="card-footer-controls"]');
    await expect(footer).toBeVisible();
    await footer.getByRole('button', { name: 'Review', exact: true }).click();
    await footer
        .getByPlaceholder('What should the owning agent review or edit on this ticket?')
        .fill('please review the acceptance criteria');
    await clickControl(
        page,
        footer.getByRole('button', { name: 'Send review prompt', exact: true }),
        /\/review-prompt$/,
    );

    const body = await apiGet<{ history: { events: EventRow[] } }>(request, `/api/tickets/${reference}/history`);
    const injected = body.history.events.find((event) => event.kind === 'message_injected');
    expect(injected, 'the review prompt logged no message_injected event').toBeDefined();
    expect(injected?.detail).toBe('review prompt to the owning KanByte agent: please review the acceptance criteria');
});

test('delete confirmation DISMISSAL makes no call and emits no event (row 20)', async ({ page, request }) => {
    const title = uniqueTitle('delete dismiss');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the delete-dismissal fixture',
    });
    const reference = created.ticket.reference;
    const kindsBefore = await historyKinds(request, reference);

    // Track every request the page makes — dismissal must issue NO DELETE.
    const methods: string[] = [];
    page.on('request', (req) => methods.push(req.method()));

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();
    await card.getByRole('button', { name: `Delete ${reference}`, exact: true }).click();
    await expect(card.getByText(`Soft-delete ${reference}?`)).toBeVisible();

    // Dismiss with Escape (and again with Cancel — both dismissals are no-calls).
    await page.keyboard.press('Escape');
    await expect(card.getByText(`Soft-delete ${reference}?`)).toHaveCount(0);
    await card.getByRole('button', { name: `Delete ${reference}`, exact: true }).click();
    await card.getByRole('button', { name: 'Cancel', exact: true }).click();
    await expect(card.getByText(`Soft-delete ${reference}?`)).toHaveCount(0);

    expect(methods).not.toContain('DELETE');
    expect(await historyKinds(request, reference)).toEqual(kindsBefore);
    const ticket = await apiGet<{ ticket: TicketResource }>(request, `/api/tickets/${reference}`);
    expect(ticket.ticket.status).toBe('pending');
    await expect(card).toBeVisible();
});

test('confirmed delete soft-deletes the ticket, logs the event, and leaves the board (row 20)', async ({
    page,
    request,
}) => {
    const title = uniqueTitle('delete confirm');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the delete-confirmation fixture',
    });
    const reference = created.ticket.reference;

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();
    await card.getByRole('button', { name: `Delete ${reference}`, exact: true }).click();
    await card.getByRole('button', { name: 'Delete', exact: true }).click();

    // The card leaves the board (inactive tickets never appear)...
    await expect(card).toHaveCount(0);
    // ...the ticket is soft-deleted (never destroyed)...
    const ticket = await apiGet<{ ticket: TicketResource }>(request, `/api/tickets/${reference}`);
    expect(ticket.ticket.status).toBe('inactive');
    // ...and the confirmed delete logged its event.
    expect(await historyKinds(request, reference)).toContain('ticket_soft_deleted');
});

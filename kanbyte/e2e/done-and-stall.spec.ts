// Terminal-state + derived-display click-throughs (Phase G4; checklist rows
// 11, 26, 27): the Done card (NO controls — no Review control anywhere,
// database id shown; fix-board-control-gaps retired the 409-refusal-toast
// leg — the endpoint's refusal stays API-side defense) and the stall badge
// (seeded stalled run ⇒ amber pill; heartbeat recovery clears it on the next
// board load).
// Against the app AS SERVED, no mocked backend; the Done fixture drives the
// real ticket to its terminal Done stage (the todos it needs are agent-minted
// — seeded through e2e/seed.mjs, fixture tooling not mocks).
import { expect, test } from '@playwright/test';

import { apiGet, apiPost, type EventRow, type TicketResource } from './helpers/api';
import { driveToDone, seedStalledRun, uniqueTitle } from './helpers/fixtures';

test('the Done card shows the database id and NO controls; it renders no Review control (rows 11, 26, 28)', async ({
    page,
    request,
}) => {
    const done = await driveToDone(request, uniqueTitle('done card'));

    await page.goto('/');
    const column = page.locator('section[aria-label="Done column"]');
    const card = column.getByTestId(`card-${done.reference}`);
    await expect(card).toBeVisible();

    // The database id is shown instead of footer controls (R7 display half).
    await expect(card).toContainText('Database id:');
    await expect(card).toContainText(`#${done.db_id}`);

    // NO controls: no header stage actions, no red X, no todo triggers, and
    // NO Review control — the Review button IS a footer control, so R7's
    // prohibition covers it (fix-board-control-gaps supersedes the "Review
    // link stays on Done" reading; the endpoint's 409 refusal stays
    // API-side defense — no UI leg to toast). The only buttons left are the
    // read/query affordances that stay on Done cards: History (Done stays
    // queryable) and the ticket's OWN todo rows' expand chevrons — the
    // single-ticket lifecycle keeps the Done ticket's todo list visible,
    // READ-ONLY (no Edit/Resume: the fixture seeded two complete todos, so
    // the count is History + the two expands).
    await expect(card.getByRole('button', { name: 'Delete', exact: true })).toHaveCount(0);
    await expect(card.getByRole('button', { name: 'Review', exact: true })).toHaveCount(0);
    await expect(card.locator('[data-slot="card-header-controls"]')).toHaveCount(0);
    await expect(card.locator('[data-slot="card-footer-controls"]')).toHaveCount(0);
    await expect(card.getByRole('button', { name: /Edit todo|Resume todo/ })).toHaveCount(0);
    await expect(card.getByRole('button', { name: /^Expand todo/ })).toHaveCount(2);
    await expect(card.getByRole('button')).toHaveCount(3); // History + the two todo expands
    await expect(card.getByRole('button', { name: 'History', exact: true })).toBeVisible();
});

test('the stall badge rides a seeded stalled run and a heartbeat clears it (row 27)', async ({ page, request }) => {
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title: uniqueTitle('stall badge'),
        description: 'the stall-badge fixture',
    });
    const reference = created.ticket.reference;
    const runId = seedStalledRun(reference);

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // The amber pill — derived display state, NOT a control.
    const badge = card.getByTestId(`stall-badge-${reference}`);
    await expect(badge).toBeVisible();
    await expect(badge).toContainText('Run stalled');

    // A heartbeat from the stalled run resumes it (Stalled → Active) and the
    // recovery is logged resolved on the ticket's timeline.
    const heartbeat = await apiPost<{ run: { db_id: number; status: string } }>(
        request,
        `/api/agent-runs/${runId}/heartbeat`,
    );
    expect(heartbeat.run.status).toBe('active');
    const history = await apiGet<{ history: { events: EventRow[] } }>(request, `/api/tickets/${reference}/history`);
    const recovery = history.history.events.find((event) => event.kind === 'stall_recovery_attempted');
    expect(recovery, 'the heartbeat logged no stall_recovery_attempted event').toBeDefined();
    expect(recovery?.detail).toContain('resolved');

    // The badge clears on the next board load (the run is no longer stalled).
    await page.reload();
    await expect(page.getByTestId(`stall-badge-${reference}`)).toHaveCount(0);
});

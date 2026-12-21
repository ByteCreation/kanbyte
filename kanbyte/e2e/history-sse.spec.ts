// History dropdown + SSE live-update click-throughs (Phase G4; checklist rows
// 8, 12). Against the app AS SERVED by the binary — the nginx-front leg of
// row 12 (`proxy_buffering off`) is deferred to H1; direct-to-binary SSE
// needs no proxy tuning and exercises the same stream + the debounced reload.
import { expect, test } from '@playwright/test';

import { apiPost, type TicketResource } from './helpers/api';
import { uniqueTitle } from './helpers/fixtures';

test('the History dropdown shows the event timeline and the database reference (row 8)', async ({ page, request }) => {
    const title = uniqueTitle('history');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the history-dropdown fixture',
    });
    const { reference, db_id } = created.ticket;

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // Lazy fetch on open: the timeline + the database reference at the bottom.
    await card.getByRole('button', { name: 'History', exact: true }).click();
    const panel = card.getByTestId('history-panel');
    await expect(panel).toBeVisible();
    await expect(panel).toContainText('Ticket created');
    await expect(panel).toContainText('human-UI');
    await expect(panel).toContainText('Database reference:');
    await expect(panel).toContainText(`#${db_id}`);
    await expect(panel).toContainText(reference);

    // Escape closes; reopening shows the timeline again (the fetch memo).
    await page.keyboard.press('Escape');
    await expect(panel).toHaveCount(0);
    await card.getByRole('button', { name: 'History', exact: true }).click();
    await expect(panel).toContainText('Ticket created');

    // Outside click closes too.
    await page.locator('h1', { hasText: 'KanByte' }).click();
    await expect(panel).toHaveCount(0);
});

test('SSE live updates refresh the board without a manual reload (row 12)', async ({ page, request }) => {
    await page.goto('/');

    // The stream is connected (the header's live indicator).
    await expect(page.getByText('Live', { exact: true })).toBeVisible();

    // An action through the API (another operator / an agent, no token here —
    // the HumanUi channel) must surface on the board WITHOUT a manual reload:
    // the stream frame schedules the debounced router.reload().
    const title = uniqueTitle('sse live');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the SSE live-update fixture',
    });

    await expect(page.getByTestId(`card-${created.ticket.reference}`)).toBeVisible({ timeout: 15_000 });
    await expect(page.getByRole('heading', { name: title })).toBeVisible();
});

// Session-recovery launch-menu click-throughs (add-session-recovery task
// 6.2; checklist rows 34, 35, 36): the rocket on actionable cards' footer
// control row opens the session-management menu — the ticket's runs (owning
// first) with status/session name/tab presence; per-run Reconnect (restores
// the tab binding of a still-available session) + Start-new-session (restart
// with the model choice) + the read-only endpoint display (D7); the refused
// reconnect offers the restart; the Done card renders no launch control (R7).
// Against the app AS SERVED, no mocked backend. Hermetic (webserver.sh's
// boot): the OpenCode endpoint is the STATELESS rule-based shim
// (e2e/opencode-shim.mjs — the developer's real server is NEVER touched) and
// HERDR_BIN is a DEAD path (the adapter degrades to synthetic tab handles —
// no real herdr workspace/tab; the DB tab records still attach, which is what
// the menu reads). The suite runs with KANBYTE_LIVE_SPAWN=false (hard
// guardrail); run fixtures go through `e2e/seed.mjs` (fixture tooling).
//
// REVIEWER NOTE (task 6.2): after a restart with the old tab still open, two
// herdr tabs CAN carry the same LABEL (labels aren't keys; the FNV-1a suffix
// keeps agent NAMES unique) — expected, no action needed. With the dead
// HERDR_BIN here no real tab exists at all; the menu's "Tab: open/none" reads
// the run's recorded tab handle.
import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test';

import { apiPost, type TicketResource } from './helpers/api';
import { driveToDone, seedRun, uniqueSlug, uniqueTitle } from './helpers/fixtures';

interface RunSummaryResource {
    db_id: number;
    role: string | null;
    session_name: string;
    status: string;
    has_tab: boolean;
    has_session: boolean;
    owning: boolean;
}

interface RunResponse {
    run: RunSummaryResource;
}

/** The shim's URL (webserver.sh's boot — kept in sync via the env default). */
function shimUrl(): string {
    return `http://127.0.0.1:${process.env['E2E_SHIM_PORT'] ?? 8897}`;
}

/** Creates the fixture Brief through the parity endpoint (no chain drives —
 *  the fixtures never touch the live-spawn paths). */
async function seedTicket(request: APIRequestContext, title: string): Promise<string> {
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the session-recovery fixture',
    });
    return created.ticket.reference;
}

/** Opens the card's launch menu and returns the menu locator. The card is
 *  scrolled into view first (a deep column card's menu opens below the fold
 *  otherwise — the same reachability HistoryDropdown relies on). The menu
 *  width matches the column (w-80, the HistoryDropdown pattern): a wider
 *  menu would overflow the viewport's LEFT edge on the first column (right-
 *  anchored, unreachable by scrolling). */
async function openMenu(page: Page, card: Locator, reference: string) {
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId(`launch-control-${reference}`).click();
    return page.getByTestId(`session-menu-${reference}`);
}

test("the launch menu lists the ticket's runs and reconnect restores a tab-closed session (row 34)", async ({
    page,
    request,
}) => {
    const title = uniqueTitle('recovery');
    const reference = await seedTicket(request, title);

    // The owning run with a LIVE session on record (the shim answers it) —
    // no herdr tab (the tab-closed case reconnect exists for).
    const runId = seedRun(reference, { session: 'ses_e2e_live' });

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    const menu = await openMenu(page, card, reference);
    await expect(menu).toBeVisible();

    // The run row: owning first, status, session name, tab NONE, and the
    // endpoint display — the single global URL, READ-ONLY (D7).
    const row = menu.getByTestId(`session-menu-run-${runId}`);
    await expect(row).toContainText('Owning run');
    await expect(row).toContainText('active');
    await expect(row).toContainText(`${reference} Brief KANBYTE`);
    await expect(row).toContainText('Tab: none');
    await expect(menu.getByTestId(`reconnect-run-${runId}`)).toBeEnabled();
    const endpoint = menu.getByTestId('session-menu-endpoint');
    await expect(endpoint).toContainText('Endpoint (read-only)');
    await expect(endpoint).toContainText(shimUrl());

    // Reconnect → 200 (the tab binds through the dead-herdr rung) → the
    // reload reflects the server: the row shows the tab OPEN.
    const reconnectResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' &&
            response.url().includes(`/api/tickets/${reference}/reconnect-session`),
    );
    await menu.getByTestId(`reconnect-run-${runId}`).click();
    const response = await reconnectResponse;
    expect(response.ok(), `reconnect failed: ${response.status()}`).toBeTruthy();
    const body = (await response.json()) as RunResponse;
    expect(body.run.db_id).toBe(runId);
    expect(body.run.has_tab).toBe(true);

    await card.getByTestId(`launch-control-${reference}`).click();
    await expect(page.getByTestId(`session-menu-run-${runId}`)).toContainText('Tab: open');

    // History carries the session_recovered event (actor human-UI — the UI
    // path; the detail is the D3 wire shape {action, run_id, session_id}).
    await card.getByRole('button', { name: 'History', exact: true }).click();
    const panel = card.getByTestId('history-panel');
    await expect(panel).toContainText('Session recovered');
    await expect(panel).toContainText('human-UI');
    await expect(panel).toContainText('"action":"reconnected"');
    await expect(panel).toContainText('"session_id":"ses_e2e_live"');
});

test('a refused reconnect (unavailable session) toasts and the run offers a new session (row 34)', async ({
    page,
    request,
}) => {
    const title = uniqueTitle('recovery-refused');
    const reference = await seedTicket(request, title);

    // The shim's `_gone` rule: the session is missing → unavailable (D1).
    const runId = seedRun(reference, { session: 'ses_e2e_gone' });

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    const menu = await openMenu(page, card, reference);

    // Reconnect → 409: the API's reason toasts through the shared channel;
    // the run's row offers the restart (D6's refused-reconnect scenario).
    const reconnectResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' &&
            response.url().includes(`/api/tickets/${reference}/reconnect-session`),
    );
    await menu.getByTestId(`reconnect-run-${runId}`).click();
    expect((await reconnectResponse).status()).toBe(409);

    await expect(page.getByTestId('action-toasts')).toContainText('unavailable');
    const row = menu.getByTestId(`session-menu-run-${runId}`);
    await expect(row).toContainText('Reconnect refused');
    await expect(menu.getByTestId(`restart-run-${runId}`)).toBeEnabled();

    // The refusal produced nothing: still no tab, no event.
    await expect(row).toContainText('Tab: none');
    // Close the menu (Escape — the documented close) BEFORE opening History:
    // with the menu open on a scrolled board, the outside-mousedown that closes
    // it adjusts the page scroll (the absolute menu extends the scrollable
    // overflow), shifting the card mid-click — the History click would land
    // off-target. Flagged in the change report as a dropdown-pattern edge case.
    await page.keyboard.press('Escape');
    await card.getByRole('button', { name: 'History', exact: true }).click();
    await expect(card.getByTestId('history-panel')).not.toContainText('Session recovered');
});

test('start-new-session with a model choice re-pairs a fresh run and History shows the event (row 35)', async ({
    page,
    request,
}) => {
    // The model choice's source: a registry agent carrying a pin.
    const agent = uniqueSlug('launcher');
    await apiPost(request, '/api/agents', {
        name: agent,
        role: 'the launcher',
        model: 'e2e-local/test-model',
        icon: null,
        enabled: true,
    });

    const title = uniqueTitle('recovery-restart');
    const reference = await seedTicket(request, title);

    // The dead-session run: restart is the door (the restart does not probe
    // the old session — a fresh one).
    const runId = seedRun(reference, { session: 'ses_e2e_gone' });

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    const menu = await openMenu(page, card, reference);

    // The model choice lists the registry pin.
    const modelChoice = menu.getByTestId(`session-menu-model-${reference}`);
    await expect(modelChoice.locator('option', { hasText: 'e2e-local/test-model' })).toHaveCount(1);
    await modelChoice.selectOption({ label: 'e2e-local/test-model' });

    // Start new session → 200 → the NEW run (the old record stays — D4).
    const restartResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' &&
            response.url().includes(`/api/tickets/${reference}/restart-session`),
    );
    await menu.getByTestId(`restart-run-${runId}`).click();
    const response = await restartResponse;
    expect(response.ok(), `restart failed: ${response.status()}`).toBeTruthy();
    const body = (await response.json()) as RunResponse;
    expect(body.run.owning).toBe(true);
    expect(body.run.has_tab).toBe(true);
    expect(body.run.has_session).toBe(true);
    expect(body.run.db_id).not.toBe(runId);

    // The reload reflects the server: the menu lists TWO runs — the old
    // record stays, the new one carries the tab, and the restarted run
    // REUSES the session name (D8 — the name reuse is intentional).
    await card.getByTestId(`launch-control-${reference}`).click();
    const menuAfter = page.getByTestId(`session-menu-${reference}`);
    const rows = menuAfter.locator('[data-testid^="session-menu-run-"]');
    await expect(rows).toHaveCount(2);
    const newRow = menuAfter.getByTestId(`session-menu-run-${body.run.db_id}`);
    await expect(newRow).toContainText('Tab: open');
    await expect(newRow).toContainText(`${reference} Brief KANBYTE`);

    // History carries the session_recovered event with the CHOSEN model.
    await card.getByRole('button', { name: 'History', exact: true }).click();
    const panel = card.getByTestId('history-panel');
    await expect(panel).toContainText('Session recovered');
    await expect(panel).toContainText('"action":"restarted"');
    await expect(panel).toContainText('"model":"e2e-local/test-model"');
});

test('the Done card renders no launch control (row 36)', async ({ page, request }) => {
    const title = uniqueTitle('recovery-done');
    const done = await driveToDone(request, title);

    await page.goto('/');
    const card = page.getByTestId(`card-${done.reference}`);
    await expect(card).toBeVisible();
    // R7: the Done card shows the database id INSTEAD of footer controls —
    // the launch rocket is one of them, so it renders nowhere (the endpoint's
    // 409 refusal on Done stays API-side defense).
    await expect(card).toContainText('Database id:');
    await expect(card.getByTestId(`launch-control-${done.reference}`)).toHaveCount(0);

    // The API agrees: recovery on a Done ticket refuses (409) — the UI never
    // gets there, the guard stands.
    const reconnect = await request.post(`/api/tickets/${done.reference}/reconnect-session`, { data: {} });
    expect(reconnect.status()).toBe(409);
    const restart = await request.post(`/api/tickets/${done.reference}/restart-session`, { data: {} });
    expect(restart.status()).toBe(409);
});

test('the board payload carries the run summaries in one fetch (row 36)', async ({ page, request }) => {
    // D6's single-fetch contract: the Inertia page props carry every ticket's
    // run summaries (owning first) — the menu renders them without a second
    // round trip. Read the page's props from the served HTML (Inertia v3
    // renders them as a `data-page` script tag: {component, props, url}).
    const title = uniqueTitle('recovery-props');
    const reference = await seedTicket(request, title);
    const runId = seedRun(reference, { session: 'ses_e2e_live' });

    await page.goto('/');
    const raw = await page.locator('script[data-page]').first().textContent();
    expect(raw).not.toBeNull();
    const pageData = JSON.parse(raw ?? '{}') as {
        props: {
            runs: Record<string, { db_id: number; owning: boolean; has_session: boolean }[]>;
            opencodeApiUrl: string;
        };
    };
    const runs = pageData.props.runs[reference] ?? [];
    expect(runs).toHaveLength(1);
    expect(runs[0].db_id).toBe(runId);
    expect(runs[0].owning).toBe(true);
    expect(runs[0].has_session).toBe(true);
    expect(pageData.props.opencodeApiUrl).toBe(shimUrl());

    // The launch menu renders from the payload (no second fetch for runs).
    const card = page.getByTestId(`card-${reference}`);
    const menu = await openMenu(page, card, reference);
    await expect(menu.getByTestId(`session-menu-run-${runId}`)).toBeVisible();
    const apiRequests: string[] = [];
    page.on('request', (req) => {
        if (req.url().includes('/api/')) {
            apiRequests.push(req.url());
        }
    });
    await expect(menu.getByTestId(`reconnect-run-${runId}`)).toBeEnabled();
    expect(apiRequests).toHaveLength(0);
});

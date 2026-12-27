// Design-system click-throughs (establish-design-system-and-ui-consistency
// tasks 2.4/3.4/4.4 — the component-test leg): the §1–§4 surfaces driven
// against the app AS SERVED — the boolean Switch contract (role/aria-checked/
// keyboard + the UNCHANGED wire: the same PUT with the 'true'/'false' string,
// D8), the theme toggle as the icon button (D4b REVERT — aria-pressed = the
// dark state, the optimistic write kept), the AgentRemove unification into the
// ONE ConfirmPopup (the inline two-step was the outlier — dismissal makes NO
// call and emits NO event), the outside-click dismissal path, and the ONE red
// scale (the destructive triggers share the danger text treatment).
//
// Against the real binary + real SQLite (platform-and-testing R4); the
// fixtures go through the parity endpoints; the suite runs with
// KANBYTE_LIVE_SPAWN=false as a hard guardrail (the spawn-off config guard) —
// the live_spawn switch here only RENDERS and DRAFTS state; nothing flips the
// gate server-side and nothing spawns.
import { expect, test } from '@playwright/test';

import { apiDelete, apiPost, apiPut, type TicketResource } from './helpers/api';
import { uniqueSlug, uniqueTitle } from './helpers/fixtures';

test('a boolean setting renders as an operable switch with the wire contract unchanged (row: settings)', async ({
    page,
    request,
}) => {
    // Idempotent clean slate: the row resolves through the BUILT-IN DEFAULT
    // (false) — the switch renders that state.
    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);

    await page.goto('/settings');
    await page.getByTestId('settings-nav-developer').click();
    const row = page.getByTestId('settings-row-live_spawn');
    const toggle = row.getByRole('switch', { name: 'Live spawn' });

    // D4: a Switch (role="switch", aria-checked = the value) — NOT a true/false
    // select (the row carries no select at all).
    await expect(toggle).toBeVisible();
    // The app-consistent track (refine-settings-discoverability item 5 — D7):
    // a BORDERED rounded rect — NOT the borderless rounded-full iOS pill (the
    // radius pin: `rounded` = 4px; the pill was 9999px).
    await expect(toggle).toHaveCSS('border-top-width', '1px');
    await expect(toggle).toHaveCSS('border-top-left-radius', '4px');
    await expect(toggle).toHaveAttribute('aria-checked', 'false');
    await expect(row.locator('select')).toHaveCount(0);

    // The PUT counter: the interaction itself must fire NOTHING (the gate
    // caution — the switch RENDERS state; drafts ride the sticky bar's Save).
    let putCount = 0;
    page.on('request', (req) => {
        if (req.method() === 'PUT' && req.url().includes('/api/settings/')) {
            putCount += 1;
        }
    });

    // Keyboard-operable: focus + Space flips aria-checked (the draft updates;
    // no auto-toggle — no PUT from the interaction).
    await toggle.focus();
    await page.keyboard.press('Space');
    await expect(toggle).toHaveAttribute('aria-checked', 'true');
    expect(putCount).toBe(0);

    // The save contract is UNCHANGED (D8): the same PUT /api/settings/{key}
    // carrying the 'true' STRING (the draft never became a boolean).
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/live_spawn'),
    );
    await page.getByTestId('settings-save').click();
    const put = await putResponse;
    expect(put.ok()).toBeTruthy();
    expect(put.request().postDataJSON()).toEqual({ value: 'true' });
    await expect(row.locator('span[title*="tier"]')).toHaveText('file');

    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);
});

test('the board theme toggle is an icon button operable from the keyboard (row: settings)', async ({
    page,
    request,
}) => {
    // Idempotent clean slate: no override → follow-OS (the boot renders light).
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/');
    await expect(page.locator('html')).not.toHaveClass(/dark/);

    // D4b REVERT: the board's theme control is the icon button again (the
    // owner's SECOND ruling — a mode choice, not an on/off setting); the
    // board page carries NO switch at all (the boolean rows live in settings).
    await expect(page.getByRole('switch')).toHaveCount(0);
    const toggle = page.getByRole('button', { name: 'Switch to dark theme' });
    await expect(toggle).toHaveAttribute('aria-pressed', 'false');

    // Keyboard activation keeps the optimistic write (lib/theme unchanged,
    // D8): PUT /api/settings/theme with the TARGET value + the .dark class.
    // (Space/Enter activate a real button — the icon-button contract.)
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/theme'),
    );
    await toggle.focus();
    await page.keyboard.press('Space');
    const put = await putResponse;
    expect(put.ok()).toBeTruthy();
    expect(put.request().postDataJSON()).toEqual({ value: 'dark' });
    // aria-pressed IS the dark state (the main board-ui spec's wording); the
    // label names the TARGET (sun → light) — it flips with the state, so the
    // post-flip assertions re-target by the NEW name.
    const flipped = page.getByRole('button', { name: 'Switch to light theme' });
    await expect(flipped).toHaveAttribute('aria-pressed', 'true');
    await expect(flipped).toHaveAttribute('aria-label', 'Switch to light theme');
    await expect(page.locator('html')).toHaveClass(/dark/);

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

test('agent remove unifies into the confirmation dialog; dismissal makes no call (row: settings)', async ({
    page,
    request,
}) => {
    const name = uniqueSlug('removee');
    await apiPost(request, '/api/agents', { name, role: 'the builder', model: null, icon: null });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agents').click();
    const row = page.getByTestId(`agents-row-${name}`);

    // Track every request — dismissal must issue NO DELETE.
    const methods: string[] = [];
    page.on('request', (req) => methods.push(req.method()));

    // D3: the inline two-step is GONE — the trigger opens the warning dialog
    // (what will be destroyed + no in-app undo + Cancel + the destructive
    // confirm), the ONE ConfirmPopup pattern.
    await row.getByTestId(`agents-remove-${name}`).click();
    await expect(row.getByText(`Remove agent ${name}?`)).toBeVisible();
    await expect(row.getByText(/no in-app undo/i)).toBeVisible();
    await expect(row.getByRole('button', { name: 'Cancel', exact: true })).toBeVisible();
    await expect(row.getByTestId(`agents-remove-confirm-${name}`)).toBeVisible();

    // Escape dismisses — NO call, NO event.
    await page.keyboard.press('Escape');
    await expect(row.getByText(`Remove agent ${name}?`)).toHaveCount(0);
    expect(methods).not.toContain('DELETE');

    // Confirming fires the DELETE through the parity endpoint; the row leaves.
    const deleteResponse = page.waitForResponse(
        (response) => response.request().method() === 'DELETE' && response.url().endsWith(`/api/agents/${name}`),
    );
    await row.getByTestId(`agents-remove-${name}`).click();
    await row.getByTestId(`agents-remove-confirm-${name}`).click();
    expect((await deleteResponse).ok()).toBeTruthy();
    await expect(page.getByTestId(`agents-row-${name}`)).toHaveCount(0);
});

test('the confirmation popup dismisses on an outside click with no call (row: board)', async ({ page, request }) => {
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title: uniqueTitle('outside-dismiss'),
        description: 'the outside-click dismissal fixture',
    });
    const reference = created.ticket.reference;

    // Track every request — dismissal must issue NO DELETE.
    const methods: string[] = [];
    page.on('request', (req) => methods.push(req.method()));

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await card.getByRole('button', { name: `Delete ${reference}`, exact: true }).click();
    await expect(card.getByText(`Soft-delete ${reference}?`)).toBeVisible();

    // The third dismissal path (Escape + Cancel are pinned in controls.spec):
    // a click outside the popup dismisses it — NO call, NO event.
    await page.locator('h1').click();
    await expect(card.getByText(`Soft-delete ${reference}?`)).toHaveCount(0);

    expect(methods).not.toContain('DELETE');
});

test('the destructive triggers share the one red scale (row: board)', async ({ page, request }) => {
    // The board red-X trigger (a pending ticket renders it)...
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title: uniqueTitle('red-scale'),
        description: 'the shared-red-scale fixture',
    });
    const reference = created.ticket.reference;

    // ...and the Agent Remove trigger (the Agents pane) — both destructive
    // triggers now render through the ONE ConfirmPopup with the danger text
    // treatment (D3: one red family; the historical three variants are gone).
    const name = uniqueSlug('redscale');
    await apiPost(request, '/api/agents', { name, role: 'the builder', model: null, icon: null });

    await page.goto('/');
    const boardTrigger = page.getByTestId(`delete-${reference}`);
    const boardColor = await boardTrigger.evaluate((element) => getComputedStyle(element).color);
    // Icon-mode trigger (D2 scope): the board red-X stays the COMPACT icon —
    // no border (only the LABELLED triggers take the button shape).
    await expect(boardTrigger).toHaveCSS('border-top-width', '0px');

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agents').click();
    const settingsTrigger = page.getByTestId(`agents-remove-${name}`);
    const settingsColor = await settingsTrigger.evaluate((element) => getComputedStyle(element).color);

    expect(boardColor).toBe(settingsColor);

    // The labelled trigger is BUTTON-shaped (refine-settings-discoverability
    // item 2 — D2): the explicit border on the ghost-danger Button.
    await expect(settingsTrigger).toHaveCSS('border-top-width', '1px');

    // The confirm act carries the solid danger fill (the other half of the one
    // red scale: solid for confirms, red text/ghost for triggers) — open the
    // popup and read the confirm button's background, then dismiss (no call).
    await settingsTrigger.click();
    const confirmFill = await page
        .getByTestId(`agents-remove-confirm-${name}`)
        .evaluate((element) => getComputedStyle(element).backgroundColor);
    // light theme: the danger token is red-600 (#dc2626).
    expect(confirmFill).toBe('rgb(220, 38, 38)');
    await page.keyboard.press('Escape');

    await apiDelete(request, `/api/agents/${name}`).catch(() => undefined);
});

test('the disabled sticky Save reads as visibly present in BOTH themes (row: settings)', async ({ page, request }) => {
    // D9 (the owner's dark-mode report — "I cannot see a save button in
    // setting at all"): the disabled primary Save must NEVER read as absent
    // on the bar — the muted disabled fill renders at FULL opacity (no
    // transparency blend) and stays legible against the bar in each theme.
    // A fresh /settings load carries no drafts → Save is disabled (the
    // pre-existing disabled-until-hasChanges behaviour). The muted tokens:
    // light = blue-300 #93c5fd; dark = slate-500 #64748b — each clearly
    // distinct from the enabled primary (blue-600 / blue-500).
    const disabledFill = { dark: 'rgb(100, 116, 139)', light: 'rgb(147, 197, 253)' };
    for (const theme of ['dark', 'light'] as const) {
        await apiPut(request, '/api/settings/theme', { value: theme });
        await page.goto('/settings');
        const save = page.getByTestId('settings-save');
        await expect(save).toBeDisabled();
        const [saveFill, barFill] = await Promise.all([
            save.evaluate((element) => getComputedStyle(element).backgroundColor),
            page.getByTestId('settings-action-bar').evaluate((element) => getComputedStyle(element).backgroundColor),
        ]);
        // The mandatory check: the disabled fill DIFFERS from the bar (and is
        // the muted token's value — visibly present, not blended away).
        expect(saveFill).not.toBe(barFill);
        expect(saveFill).toBe(disabledFill[theme]);
    }

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

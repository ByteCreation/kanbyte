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
// the live_spawn switch here RENDERS state and, under §9's auto-save, its
// change saves IMMEDIATELY (the wire contract unchanged); the cleanup restores
// the baseline and nothing spawns.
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

    // Keyboard-operable: focus + Space flips aria-checked. Under §9's
    // auto-save the change fires the PUT IMMEDIATELY — the interaction IS the
    // save trigger now (no Save click; the spawn-off env guard + the suite's
    // no-spawn discipline stand, and the cleanup restores the baseline).
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/live_spawn'),
    );
    await toggle.focus();
    await page.keyboard.press('Space');
    await expect(toggle).toHaveAttribute('aria-checked', 'true');

    // The save contract is UNCHANGED (D8): the same PUT /api/settings/{key}
    // carrying the 'true' STRING (the value never became a boolean) — fired
    // by the keyboard interaction itself.
    const put = await putResponse;
    expect(put.ok()).toBeTruthy();
    expect(put.request().postDataJSON()).toEqual({ value: 'true' });
    await expect(row.locator('span[title*="tier"]')).toHaveText('file');
    // The per-field indicator greens the row (§9.3).
    await expect(row.getByTestId('settings-save-status-live_spawn')).toHaveText('Saved');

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

test('the per-field save feedback reads as visibly present in BOTH themes (row: settings)', async ({
    page,
    request,
}) => {
    // §9 (the save-behaviour unification): the sticky Save bar is REMOVED —
    // the per-field indicator IS the save-outcome surface now, so ITS
    // visibility is the contract this leg pins (the successor of the old
    // disabled-Save pin — the owner's dark-mode report family: the feedback
    // must NEVER read as absent in either theme). The GREEN saved indicator
    // renders the semantic success token at its per-theme value (light
    // green-700 #15803d / dark green-400 #4ade80) — visibly present, not
    // blended away.
    const successText = { dark: 'rgb(74, 222, 128)', light: 'rgb(21, 128, 61)' };
    for (const theme of ['dark', 'light'] as const) {
        await apiPut(request, '/api/settings/theme', { value: theme });
        // The clean slate: the row resolves through the built-in default
        // (false) — the switch renders that state; the flip below is a
        // genuine change.
        await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);
        await page.goto('/settings');
        await page.getByTestId('settings-nav-developer').click();
        const row = page.getByTestId('settings-row-live_spawn');
        // The immediate save (§9): the switch's change fires the PUT; the row
        // greens its per-field indicator.
        const putResponse = page.waitForResponse(
            (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/live_spawn'),
        );
        await row.getByRole('switch', { name: 'Live spawn' }).click();
        expect((await putResponse).ok()).toBeTruthy();
        const indicator = row.getByTestId('settings-save-status-live_spawn');
        await expect(indicator).toBeVisible();
        await expect(indicator).toHaveText('Saved');
        // The mandatory check: the indicator's colour IS the success token's
        // per-theme value (visibly present — the semantic green, not a
        // blended zinc).
        const colour = await indicator.evaluate((element) => getComputedStyle(element).color);
        expect(colour).toBe(successText[theme]);
    }

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);
});

// -- remediate-design-consistency-audit (owner green-light batch 2026-12-29):
// the token-conformance legs — the surfaces the audit remediation CHANGED,
// pinned at their TOKEN values in BOTH themes (the established token-colour pin
// pattern above: computed-style rgb equality per theme, the theme loop via the
// server-rendered head script). The progress bar (finding 1) + the badge tones
// (finding 2); the warning-token surfaces (findings 3/4 — MATCH_HIGHLIGHT is
// class-only with no colour pin; the setup banners keep their testid pins in
// setup.spec.ts) ride the same tokens and need no new leg. -------------------------------------------------------------------

test('the Inertia progress bar rides the primary token in both themes (row: settings)', async ({ page, request }) => {
    // The audit finding 1 (H1 — the status indicator rides the system palette):
    // the progress bar's hardcoded '#F53003' is gone — the colour option is
    // 'var(--kb-primary)', which Inertia inlines VERBATIM into its injected
    // progress CSS, resolving AT RENDER TIME (the token's per-theme value in
    // BOTH themes; a theme toggle flips it with no re-read). The observable
    // (the spec scenario): the bar's computed colour IS the primary token's
    // value — light blue-600 #2563eb / dark blue-500 #3b82f6.
    const primaryBar = { light: 'rgb(37, 99, 235)', dark: 'rgb(59, 130, 246)' };
    for (const theme of ['light', 'dark'] as const) {
        await apiPut(request, '/api/settings/theme', { value: theme });
        // The leg runs FROM the settings page: its event-stream handler is
        // EMPTY (Settings.tsx — no reload-per-event), so the visit below is
        // the ONLY visit in flight. The BOARD page's SSE-driven debounced
        // reload (Board.tsx handleEvent → router.reload) would otherwise
        // interrupt a board-side visit — the observed second inertia:start
        // clearing the progress render (the first debug round's failure).
        await page.goto('/settings');
        // The visit must OUTLIVE the progress component's 250ms start delay —
        // delay the '/' document request (the pathname predicate matches the
        // document/XHR only, never the /api/* calls; the E2E_BASE_URL override
        // keeps the host out of the pattern).
        await page.route(
            (url) => url.pathname === '/',
            async (route) => {
                await new Promise((resolve) => setTimeout(resolve, 700));
                await route.continue();
            },
        );
        // The settings page's SOLE exit (the close X) IS an Inertia visit to
        // the board — the bar shows while the delayed visit is in flight,
        // resolving against the CURRENT document's theme (the settings page
        // renders the PUT theme via the server head script).
        await page.getByTestId('settings-close').click();
        const bar = page.locator('#nprogress .bar');
        await expect(bar).toBeVisible();
        const barColor = await bar.evaluate((element) => getComputedStyle(element).backgroundColor);
        expect(barColor).toBe(primaryBar[theme]);
        await page.unroute((url) => url.pathname === '/');
        // The visit completes — the board renders (no bar residue).
        await expect(page.getByRole('heading', { name: 'Kanbyte', level: 1 })).toBeVisible();
    }

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

test('the badge success + warning tones render the token tint family in both themes (row: settings)', async ({
    page,
    request,
}) => {
    // The audit finding 2: the success tone rode EMERALD (an off-palette hue
    // beside the system's GREEN success role) and the warning tone raw amber
    // with `dark:` pairs — both now ride the token tint families (the taxonomy
    // + testids unchanged). The surfaces (the task's pair): the SOURCE badge on
    // a file-tier row (SOURCE_TONES: file → success) + the secret row's warning
    // badge. The per-theme computed values (the token block's explicit values):
    //   success — soft green-50 #f0fdf4 / green-950 #052e16; text green-700
    //     #15803d / green-400 #4ade80
    //   warning — soft amber-50 #fffbeb / amber-950/40 rgb(69 26 3 / 0.4);
    //     text amber-700 #b45309 / amber-400 #fbbf24
    const successTint = {
        light: { bg: 'rgb(240, 253, 244)', text: 'rgb(21, 128, 61)' },
        dark: { bg: 'rgb(5, 46, 22)', text: 'rgb(74, 222, 128)' },
    };
    const warningTint = {
        light: { bg: 'rgb(255, 251, 235)', text: 'rgb(180, 83, 9)' },
        dark: { bg: 'rgba(69, 26, 3, 0.4)', text: 'rgb(251, 191, 36)' },
    };

    for (const theme of ['light', 'dark'] as const) {
        await apiPut(request, '/api/settings/theme', { value: theme });
        // A file-tier row (the success source badge): the live_spawn override
        // puts its source at 'file' (the built-in default resolves to
        // 'default' — the muted tone).
        await apiPut(request, '/api/settings/live_spawn', { value: 'true' });
        await page.goto('/settings');

        // The SOURCE badge (success tone): the file-tier row's tier badge.
        await page.getByTestId('settings-nav-developer').click();
        const sourceBadge = page.getByTestId('settings-row-live_spawn').getByText('file', { exact: true });
        await expect(sourceBadge).toBeVisible();
        const sourceBg = await sourceBadge.evaluate((element) => getComputedStyle(element).backgroundColor);
        const sourceText = await sourceBadge.evaluate((element) => getComputedStyle(element).color);
        expect(sourceBg).toBe(successTint[theme].bg);
        expect(sourceText).toBe(successTint[theme].text);

        // The WARNING badge: the secret row's 'secret' badge (the runtime pane;
        // the secret stays listed valueless — D5).
        await page.getByTestId('settings-nav-agent-runtime').click();
        const secretBadge = page.getByTestId('settings-row-opencode_password').getByText('secret', { exact: true });
        await expect(secretBadge).toBeVisible();
        const secretBg = await secretBadge.evaluate((element) => getComputedStyle(element).backgroundColor);
        const secretText = await secretBadge.evaluate((element) => getComputedStyle(element).color);
        expect(secretBg).toBe(warningTint[theme].bg);
        expect(secretText).toBe(warningTint[theme].text);
    }

    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

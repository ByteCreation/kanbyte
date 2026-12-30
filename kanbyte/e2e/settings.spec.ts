// Settings-page click-throughs (add-settings-page task 7.1; board-ui;
// redesign-settings-page; refine-settings-ux-and-prompt-variables — including
// its §9 save-behaviour unification): the board's gear affordance navigates to
// /settings — the master-detail shell (vertical section nav from the registry
// groups + one pane per section). Editing is AUTO-SAVE (§9 — the sticky
// Save/Cancel bar is REMOVED): selects/toggles/the theme select fire ONE PUT
// /api/settings/{key} ON CHANGE (one config_changed per changed key — the SAME
// parity doors agents use, design decision 9); text inputs DEBOUNCE (~1s idle)
// into one PUT per field; the Prompts pane saves the same way (the content
// editor debounced, the model selector immediate — ONE PUT /api/prompts/{stage}
// per changed stage, content + model); every field reports its outcome through
// its per-field green/red indicator, and the row reflects its saved value in
// place (no full-page reload per change). Plus the settings-local filter, and
// the theme override taking effect on the server-rendered head script (D3 — no
// client storage). Against the app AS SERVED (binary front), no mocked backend:
// real SQLite, real services.
//
// The dual-path event-shape parity (config_changed frames, actor-only
// difference) is pinned by the cargo contract pilot
// (tests/contract.rs::the_settings_pilot_...); settings events are ticketless,
// so this leg asserts the resulting STATE via the UI + GET snapshot instead.
import { expect, test } from '@playwright/test';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { apiDelete, apiGet, apiPost, apiPut } from './helpers/api';

interface SettingResource {
    key: string;
    group: string;
    label: string;
    type: string;
    value: string | number | boolean | null;
    source: string;
    secret: boolean;
}

interface SettingsBody {
    settings: SettingResource[];
}

test('the gear affordance opens the settings shell with section nav and panes (row: settings)', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('open-settings').click();
    await expect(page).toHaveURL(/\/settings$/);
    // The header's left side (refine-settings-ux-and-prompt-variables item
    // 3): the Kanbyte brand (the board header's treatment) + the muted
    // "Settings" page label beside it.
    await expect(page.getByRole('heading', { name: 'Kanbyte', level: 1 })).toBeVisible();
    await expect(page.locator('header').getByText('Settings', { exact: true })).toBeVisible();

    // The nav lists the registry's groups — the essential-carrying "Project"
    // group pins to the TOP (Batch E's data-driven pinning; Batch F lifted
    // project_dir into it); the first section is active on arrival (marked for
    // assistive technology).
    await expect(page.getByTestId('settings-nav-project')).toBeVisible();
    await expect(page.getByTestId('settings-nav-appearance')).toBeVisible();
    await expect(page.getByTestId('settings-nav-agent-runtime')).toBeVisible();
    await expect(page.getByTestId('settings-nav-agents')).toBeVisible();
    await expect(page.getByTestId('settings-nav-prompts')).toBeVisible();
    await expect(page.getByTestId('settings-nav-developer')).toBeVisible();
    await expect(page.getByTestId('settings-nav-appearance')).toHaveAttribute('aria-current', 'true');
    // Developer is the LAST nav section (add-developer-section-deep-links D1;
    // the Batch E essential-first pinning keeps it last — the Project group
    // leads ABOVE everything); the dedicated Prompts section
    // (add-stage-prompt-files; the display rename keeps the testids) renders
    // immediately BEFORE it — the Developer-last invariant holds. Appearance
    // stays the default-on-arrival section.
    const navButtons = page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button');
    await expect(navButtons).toHaveCount(6);
    await expect(navButtons.nth(0)).toHaveAttribute('data-testid', 'settings-nav-project');
    await expect(navButtons.nth(4)).toHaveAttribute('data-testid', 'settings-nav-prompts');
    await expect(navButtons.nth(5)).toHaveAttribute('data-testid', 'settings-nav-developer');

    // The active pane: heading = the group label, helper line = the group's
    // description, and the Appearance items render.
    const appearancePane = page.getByTestId('settings-pane-appearance');
    await expect(appearancePane.getByRole('heading', { name: 'Appearance', level: 2 })).toBeVisible();
    await expect(appearancePane.getByTestId('settings-pane-description')).not.toBeEmpty();
    await expect(appearancePane.getByTestId('settings-row-theme')).toBeVisible();

    // Selecting a nav item shows its pane and moves the active mark.
    await page.getByTestId('settings-nav-agent-runtime').click();
    const runtimePane = page.getByTestId('settings-pane-agent-runtime');
    await expect(runtimePane.getByRole('heading', { name: 'Agent runtime', level: 2 })).toBeVisible();
    await expect(page.getByTestId('settings-nav-agent-runtime')).toHaveAttribute('aria-current', 'true');
    await expect(page.getByTestId('settings-nav-appearance')).not.toHaveAttribute('aria-current', 'true');

    // All twelve registry items render across the panes (D8 +
    // add-agent-registry + add-developer-section-deep-links + Batch F's
    // Project group) — the runtime pane carries eight, the secret last there.
    for (const key of [
        'opencode_model',
        'opencode_api_url',
        'herdr_bin',
        'heartbeat_timeout_seconds',
        'stall_timeout_seconds',
        'high_thinking',
        'kanbyte_api_base',
        'opencode_password',
    ]) {
        await expect(runtimePane.getByTestId(`settings-row-${key}`)).toBeVisible();
    }
    // Batch F: project_dir homes its OWN "Project" pane (the registry move —
    // the essential-first pinning puts it on TOP of the nav).
    await page.getByTestId('settings-nav-project').click();
    const projectPane = page.getByTestId('settings-pane-project');
    await expect(projectPane.getByRole('heading', { name: 'Project', level: 2 })).toBeVisible();
    await expect(projectPane.getByTestId('settings-pane-description')).not.toBeEmpty();
    await expect(projectPane.getByTestId('settings-row-project_dir')).toBeVisible();
    await page.getByTestId('settings-nav-agents').click();
    await expect(page.getByTestId('settings-row-agent.default_assigned')).toBeVisible();

    // The Developer pane (add-developer-section-deep-links): live_spawn moved
    // out of Agent runtime into its own section — the row renders there, with
    // the group's helper text under the heading.
    await page.getByTestId('settings-nav-developer').click();
    const developerPane = page.getByTestId('settings-pane-developer');
    await expect(developerPane.getByRole('heading', { name: 'Developer', level: 2 })).toBeVisible();
    await expect(developerPane.getByTestId('settings-pane-description')).not.toBeEmpty();
    await expect(developerPane.getByTestId('settings-row-live_spawn')).toBeVisible();

    // The row's description line (restructure-settings-rows D1/D6): the
    // pinned registry copy rides the wire to the render — the EXACT string
    // ties registry → wire → render end-to-end (a future copy change breaks
    // this deliberately).
    await expect(
        developerPane.getByText('Gates whether Go may spawn real agents — the live-run cost control. Off by default.'),
    ).toBeVisible();

    // The secret item (D5): listed, valueless, NOT editable here — no draft
    // control at all (the read-then-Edit toggle is gone; secrets stay locked).
    const secretRow = runtimePane.getByTestId('settings-row-opencode_password');
    await page.getByTestId('settings-nav-agent-runtime').click();
    await expect(secretRow.getByText('Set via environment')).toBeVisible();
    await expect(secretRow.getByTestId('settings-edit-opencode_password')).toHaveCount(0);
    await expect(secretRow.locator('input, select, button')).toHaveCount(0);
});

test('the theme select saves immediately through the optimistic path and clears back (row: settings)', async ({
    page,
    request,
}) => {
    // Idempotent clean slate (the dev server may carry accumulated state).
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/settings');
    // Appearance is the default section; the override is unset (the badge
    // reads `default` — the value follows the OS). The select shows the
    // APPLIED theme (§9.2 — the select rides the optimistic lib/theme path;
    // the boot renders light, so it reads 'light').
    const themeBadge = page.getByTestId('settings-row-theme').locator('span[title*="tier"]');
    await expect(themeBadge).toHaveText('default');
    const themeSelect = page.getByLabel('Theme value');
    await expect(themeSelect).toHaveValue('light');

    // IMMEDIATE save (§9.1/§9.2 — no Save click): picking a theme fires ONE
    // PUT /api/settings/theme on change through the SHARED optimistic path —
    // the theme applies WITHOUT a manual refresh (the owner's core ask).
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/theme'),
    );
    await themeSelect.selectOption('dark');
    const put = await putResponse;
    expect(put.ok()).toBeTruthy();
    expect(put.request().postDataJSON()).toEqual({ value: 'dark' });

    // The optimistic flip: the app theme flips on the spot (no refresh).
    await expect(page.locator('html')).toHaveClass(/dark/);
    // The row reflects its saved value IN PLACE (§9 — no reload per change):
    // the source badge flips to the file tier client-side, the select holds
    // the pick, and the per-field indicator greens (§9.3).
    await expect(themeBadge).toHaveText('file');
    await expect(themeSelect).toHaveValue('dark');
    await expect(page.getByTestId('settings-save-status-theme')).toHaveText('Saved');
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    const theme = body.settings.find((item) => item.key === 'theme');
    expect(theme?.value).toBe('dark');
    expect(theme?.source).toBe('file');

    // D3 end-to-end: the entry takes effect on the SERVER-RENDERED head
    // script — the board page loads with the dark class applied pre-paint.
    await page.goto('/');
    await expect(page.locator('html')).toHaveClass(/dark/);

    // Clear the entry: the value falls to the built-in default (the
    // follow-OS theme), and the head script stops pinning dark. The clear is
    // gated behind the destructive-act confirmation (item 2) — confirming
    // fires the DELETE (the row re-resolves through its reload).
    await page.goto('/settings');
    await page.getByTestId('settings-clear-theme').click();
    await page.getByTestId('settings-clear-confirm-theme').getByRole('button', { name: 'Remove the entry' }).click();
    await expect(themeBadge).toHaveText('default');
    // The Inertia reload PRESERVES client state (documented Inertia
    // behaviour), so the select keeps the client's theme state across the
    // reload; a FRESH load re-hydrates it to the applied theme — the
    // override is gone, the boot renders light (the follow-OS default).
    await page.goto('/settings');
    await expect(page.getByLabel('Theme value')).toHaveValue('light');
    await page.goto('/');
    await expect(page.locator('html')).not.toHaveClass(/dark/);
});

test('the board theme toggle writes the setting and survives a reload (row: settings)', async ({ page, request }) => {
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/');
    await expect(page.locator('html')).not.toHaveClass(/dark/);

    // The board's toggle: optimistic flip + PUT /api/settings/theme.
    // (D4b REVERT: the toggle is the icon button again — aria-pressed the
    // dark state; the conditional label names the TARGET.)
    await page.getByRole('button', { name: 'Switch to dark theme' }).click();
    await expect(page.locator('html')).toHaveClass(/dark/);

    // Persistence lives SERVER-SIDE (D3): a fresh load still renders dark —
    // no client storage involved.
    await page.reload();
    await expect(page.locator('html')).toHaveClass(/dark/);
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    expect(body.settings.find((item) => item.key === 'theme')?.source).toBe('file');

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

test('the live_spawn draft writes and clears a kanbyte.env entry (row: settings)', async ({ page, request }) => {
    // Idempotent clean slate (the dev server may carry accumulated state).
    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);

    // The file tier (add-file-driven-config D4): after the clear, live_spawn
    // resolves through the BUILT-IN DEFAULT (false — the registry default AND
    // the spawn guard's value). Capture it as the baseline; the entry below
    // takes the OPPOSITE value, so the suite's spawn behavior never flips
    // mid-run.
    let body = await apiGet<SettingsBody>(request, '/api/settings');
    const baseline = body.settings.find((item) => item.key === 'live_spawn')?.value === true;
    const override = baseline ? 'false' : 'true';

    await page.goto('/settings');
    await page.getByTestId('settings-nav-developer').click();
    // The row shows the default tier until a file entry exists.
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('default');

    // Boolean items edit through the Switch (D4); the change fires the PUT
    // IMMEDIATELY (§9 — no Save click; the wire unchanged: the 'true'/'false'
    // STRING, D8). The switch renders the resolved state — flip it when the
    // override differs from it.
    const liveSpawnSwitch = page.getByRole('switch', { name: 'Live spawn' });
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/live_spawn'),
    );
    if ((await liveSpawnSwitch.getAttribute('aria-checked')) !== (override === 'true' ? 'true' : 'false')) {
        await liveSpawnSwitch.click();
    }
    expect((await putResponse).ok()).toBeTruthy();
    // The row reflects its saved value IN PLACE (§9): the badge flips to the
    // file tier client-side + the per-field indicator greens (§9.3).
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('file');
    await expect(page.getByTestId('settings-save-status-live_spawn')).toHaveText('Saved');
    body = await apiGet<SettingsBody>(request, '/api/settings');
    let liveSpawn = body.settings.find((item) => item.key === 'live_spawn');
    expect(liveSpawn?.value).toBe(override === 'true');
    expect(liveSpawn?.source).toBe('file');

    // Clear: the entry leaves the file and the value falls to the BUILT-IN
    // DEFAULT (the clear-falls-to-default resolution — the env tier retired).
    // Gated behind the destructive-act confirmation (item 2).
    await page.getByTestId('settings-clear-live_spawn').click();
    await page
        .getByTestId('settings-clear-confirm-live_spawn')
        .getByRole('button', { name: 'Remove the entry' })
        .click();
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('default');
    body = await apiGet<SettingsBody>(request, '/api/settings');
    liveSpawn = body.settings.find((item) => item.key === 'live_spawn');
    expect(liveSpawn?.source).toBe('default');
    expect(liveSpawn?.value).toBe(baseline);
});

test('the settings filter narrows the nav and the pane contents (row: settings)', async ({ page }) => {
    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();
    const filter = page.getByTestId('settings-filter');

    // Filter by key substring: the nav keeps only the sections with matches,
    // the pane keeps only the matching item, and the match is highlighted.
    await filter.fill('heartbeat');
    await expect(page.getByTestId('settings-nav-agent-runtime')).toBeVisible();
    await expect(page.getByTestId('settings-nav-appearance')).toHaveCount(0);
    await expect(page.getByTestId('settings-nav-agents')).toHaveCount(0);
    await expect(page.getByTestId('settings-nav-developer')).toHaveCount(0);
    const heartbeatRow = page.getByTestId('settings-row-heartbeat_timeout_seconds');
    await expect(heartbeatRow).toBeVisible();
    await expect(heartbeatRow).toHaveAttribute('data-match', 'true');
    // The match highlight (refine-settings-discoverability item 4): the
    // matched row carries the highlight BORDER (theme-independent — the
    // non-matched rows carry no full border).
    await expect(heartbeatRow).toHaveCSS('border-top-width', '1px');
    await expect(page.getByTestId('settings-row-live_spawn')).toHaveCount(0);
    await expect(page.getByTestId('settings-row-opencode_password')).toHaveCount(0);

    // Case-insensitive label matching; effective-value matching finds the
    // stall timeout by its resolved value.
    await filter.fill('STALL');
    await expect(page.getByTestId('settings-row-stall_timeout_seconds')).toBeVisible();
    await expect(page.getByTestId('settings-row-heartbeat_timeout_seconds')).toHaveCount(0);
    await filter.fill('600');
    await expect(page.getByTestId('settings-row-stall_timeout_seconds')).toBeVisible();

    // A section with no matches leaves an empty pane (and the nav).
    await filter.fill('');
    await page.getByTestId('settings-nav-appearance').click();
    await filter.fill('heartbeat');
    await expect(page.getByTestId('settings-nav-appearance')).toHaveCount(0);
    await expect(page.getByTestId('settings-pane-appearance')).toBeVisible();
    await expect(page.getByTestId('settings-no-matches')).toBeVisible();
    await expect(page.getByTestId('settings-row-theme')).toHaveCount(0);

    // Clearing the filter restores the full nav and pane.
    await filter.fill('');
    await expect(page.getByTestId('settings-nav-appearance')).toBeVisible();
    await expect(page.getByTestId('settings-row-theme')).toBeVisible();
});

test('the section deep link activates the section and the nav click syncs the URL (row: settings)', async ({
    page,
}) => {
    // add-developer-section-deep-links D3: ?section=<slug> addresses a section
    // (the slug is the group's existing testid slug — exact, case-sensitive
    // match). The server ignores the param; the selection is client state read
    // on mount.
    await page.goto('/settings?section=developer&keep=me');
    const developerPane = page.getByTestId('settings-pane-developer');
    await expect(developerPane.getByRole('heading', { name: 'Developer', level: 2 })).toBeVisible();
    await expect(developerPane.getByTestId('settings-row-live_spawn')).toBeVisible();
    await expect(page.getByTestId('settings-nav-developer')).toHaveAttribute('aria-current', 'true');

    // A nav click updates the URL's section param — history REPLACE: no page
    // reload (the marker set below survives — a reload would wipe it), no
    // server round-trip, and the OTHER query params preserved.
    await page.evaluate(() => {
        (window as unknown as { deepLinkMarker?: boolean }).deepLinkMarker = true;
    });
    await page.getByTestId('settings-nav-agents').click();
    await expect(page).toHaveURL(/\/settings\?section=agents&keep=me$/);
    expect(await page.evaluate(() => (window as unknown as { deepLinkMarker?: boolean }).deepLinkMarker)).toBe(true);
    await expect(page.getByTestId('settings-pane-agents')).toBeVisible();
    await expect(page.getByTestId('settings-nav-appearance')).not.toHaveAttribute('aria-current', 'true');
});

test('an unknown section slug falls back to the default section without error (row: settings)', async ({ page }) => {
    // add-developer-section-deep-links D3: an unknown `section` value falls
    // back to the default first section (Appearance) — no error surfaced.
    await page.goto('/settings?section=nope');
    await expect(page.getByTestId('settings-pane-appearance')).toBeVisible();
    await expect(page.getByTestId('settings-nav-appearance')).toHaveAttribute('aria-current', 'true');
    await expect(page.getByTestId('settings-row-theme')).toBeVisible();
    // No error surfaced: the toast stack renders nothing (it returns null
    // while empty).
    await expect(page.getByTestId('action-toasts')).toHaveCount(0);
});

test('a partial save stands the successful field and reds the failed one (row: settings)', async ({
    page,
    request,
}) => {
    // The seeded baseline (the file tier): the clean slates below remove the
    // shim entry, so the cleanup PUTs it back (a DELETE would fall to the
    // built-in default 4096 — the suite's OpenCode endpoint must stay the shim
    // for every later spec).
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const apiUrlBaseline = baselineBody.settings.find((item) => item.key === 'opencode_api_url');

    // Idempotent clean slates for both fields this test drives.
    await apiDelete(request, '/api/settings/opencode_api_url').catch(() => undefined);
    await apiDelete(request, '/api/settings/heartbeat_timeout_seconds').catch(() => undefined);

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // Two edited text fields in one pane — each debounced save fires on its
    // own (~1s idle, §9): a valid new API URL and an INVALID heartbeat value —
    // non-empty (so it passes the framework's `required` gate) but refused by
    // the registry's positive-integer rule, so the 422 reason names the key.
    const refusal = page.waitForResponse(
        (response) =>
            response.request().method() === 'PUT' && response.url().includes('/api/settings/heartbeat_timeout_seconds'),
    );
    await page.getByLabel('OpenCode API URL value').fill('http://127.0.0.1:9999');
    await page.getByLabel('Heartbeat timeout (seconds) value').fill('abc');

    // The failed field reds its OWN indicator with the API's message (naming
    // the key — §9.3: the scoped feedback, not merely the toast), keeps the
    // value for correction, and the toast still carries it through the shared
    // channel.
    expect((await refusal).status()).toBe(422);
    await expect(page.getByTestId('action-toasts')).toContainText('heartbeat_timeout_seconds');
    await expect(page.getByLabel('Heartbeat timeout (seconds) value')).toHaveValue('abc');
    const failedIndicator = page.getByTestId('settings-save-status-heartbeat_timeout_seconds');
    await expect(failedIndicator).toBeVisible();
    await expect(failedIndicator).toContainText('heartbeat_timeout_seconds');

    // The successful save stands IN PLACE (§9 — no reload per change): the row
    // shows the new source (the client-side flip) + greens its indicator; the
    // refused field stored nothing.
    await expect(page.getByTestId('settings-row-opencode_api_url').locator('span[title*="tier"]')).toHaveText('file');
    await expect(page.getByTestId('settings-save-status-opencode_api_url')).toHaveText('Saved');
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    expect(body.settings.find((item) => item.key === 'opencode_api_url')?.value).toBe('http://127.0.0.1:9999');
    expect(body.settings.find((item) => item.key === 'opencode_api_url')?.source).toBe('file');
    expect(body.settings.find((item) => item.key === 'heartbeat_timeout_seconds')?.source).not.toBe('file');

    // The baseline restored: the shim entry PUT back through the file tier.
    await apiDelete(request, '/api/settings/opencode_api_url').catch(() => undefined);
    if (apiUrlBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/opencode_api_url', { value: String(apiUrlBaseline.value) });
    }
});

test('the settings controls are keyboard-operable (row: settings)', async ({ page, request }) => {
    await page.goto('/settings');

    // Nav items are real buttons: focus + Enter switches the section.
    await page.getByTestId('settings-nav-agent-runtime').focus();
    await page.keyboard.press('Enter');
    await expect(
        page.getByTestId('settings-pane-agent-runtime').getByRole('heading', { name: 'Agent runtime', level: 2 }),
    ).toBeVisible();
    await expect(page.getByTestId('settings-nav-agent-runtime')).toHaveAttribute('aria-current', 'true');

    // Inputs are keyboard-operable native controls: focus, type, the value
    // moves. Under auto-save (§9) the typed value PUTs on its own — the
    // ~1s-idle debounce fires ONE PUT per field (no Save click); the row
    // reports the outcome (the green indicator) and the store carries the
    // value. The baseline rides back at the end (the seeded file tier).
    const before = await apiGet<SettingsBody>(request, '/api/settings');
    const herdrBefore = before.settings.find((item) => item.key === 'herdr_bin');
    const herdrInput = page.getByLabel('herdr binary value');
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/herdr_bin'),
    );
    await herdrInput.focus();
    await herdrInput.press('Control+a');
    await page.keyboard.type('kbd-bin');
    await expect(herdrInput).toHaveValue('kbd-bin');
    expect((await putResponse).ok()).toBeTruthy();
    await expect(page.getByTestId('settings-row-herdr_bin').locator('span[title*="tier"]')).toHaveText('file');
    await expect(page.getByTestId('settings-save-status-herdr_bin')).toHaveText('Saved');
    const after = await apiGet<SettingsBody>(request, '/api/settings');
    const herdrAfter = after.settings.find((item) => item.key === 'herdr_bin');
    expect(herdrAfter?.source).toBe('file');
    expect(herdrAfter?.value).toBe('kbd-bin');

    // The baseline restored (file-tier semantics: the seeded baseline PUTs
    // back; anything else DELETEs).
    if (herdrBefore?.source === 'file') {
        await apiPut(request, '/api/settings/herdr_bin', { value: String(herdrBefore.value) }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/herdr_bin').catch(() => undefined);
    }
});

test('every enterable key saves through its pane and resolves (row: settings)', async ({ page, request }) => {
    // add-e2e-flow-suite task 7.3 — the UI door's COVERAGE counterpart to the
    // harness's Leg B API door: all eleven enterable registry keys (twelve
    // minus the env-only secret), each driven draft-then-save through its
    // pane (Appearance: theme; Project: project_dir — Batch F's own group;
    // Agent runtime: the seven; Agents: default_assigned; Developer:
    // live_spawn — add-developer-section-deep-links moved it out of the
    // runtime pane), asserting ONE PUT per changed
    // field, the source badge flipping to file, and the value resolving. The
    // secret (opencode_password) stays listed-valueless-and-locked (D5).
    //
    // The eleven enterable keys + a distinctive target value each. The targets
    // are chosen clear of every seeded/default baseline the boot resolves
    // (live_spawn=false seeded file, high_thinking=true default,
    // herdr_bin=/nonexistent/… seeded file, opencode_api_url=the shim seeded
    // file, kanbyte_api_base=:8000/api default, …), so every draft is a
    // genuine CHANGE (a draft equal to the resolved value would not PUT).
    const TARGETS: Record<string, string> = {
        theme: 'dark',
        live_spawn: 'true',
        opencode_model: 'llama-local/ui-probe-model',
        opencode_api_url: 'http://127.0.0.1:9991',
        herdr_bin: 'kbd-ui-probe',
        heartbeat_timeout_seconds: '111',
        stall_timeout_seconds: '222',
        high_thinking: 'false',
        kanbyte_api_base: 'http://127.0.0.1:9992/api',
        'agent.default_assigned': 'e2e-ui-probe',
        project_dir: '/srv/e2e-ui-probe-dir',
    };
    const ENTERABLE = Object.keys(TARGETS);
    const PROBE_AGENT = 'e2e-ui-probe';

    // The seeded baseline (the file tier): captured BEFORE the clean slates
    // remove the file entries — the cleanup below PUTs the file-tier baselines
    // back (a DELETE would fall to the built-in defaults and hand herdr_bin to
    // the REAL herdr on PATH + the OpenCode endpoint to :4096).
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const baselines = new Map(baselineBody.settings.map((item) => [item.key, item]));

    // Idempotent clean slates: clear every entry this test drives, and
    // re-register the probe agent (the default_assigned choice validates
    // against the ENABLED pool — the agent must exist before the page loads so
    // the select carries it as an option).
    for (const key of ENTERABLE) {
        await apiDelete(request, `/api/settings/${key}`).catch(() => undefined);
    }
    await apiDelete(request, `/api/agents/${PROBE_AGENT}`).catch(() => undefined);
    await apiPost(request, '/api/agents', { name: PROBE_AGENT, role: 'executor', model: 'llama-local/ui-probe' });

    // The PUT counter: ONE per changed field (§9 — the EDITS fire the PUTs:
    // selects/toggles on change, text inputs after their ~1s-idle debounce).
    // Registered once; reset before each pane's edits (the resets scope the
    // count to the pane under test).
    let putCount = 0;
    page.on('request', (req) => {
        if (req.method() === 'PUT' && req.url().includes('/api/settings/')) {
            putCount += 1;
        }
    });

    await page.goto('/settings');

    const badge = (key: string) => page.getByTestId(`settings-row-${key}`).locator('span[title*="tier"]');

    // -- Appearance pane: theme (a choice select — the optimistic §9.2 path
    // fires the PUT on change). ---------------------------
    await page.getByTestId('settings-nav-appearance').click();
    await expect(page.getByTestId('settings-row-theme')).toBeVisible();
    putCount = 0;
    await page.getByLabel('Theme value').selectOption('dark');
    await expect(badge('theme')).toHaveText('file');
    expect(putCount).toBe(1);

    // -- Project pane: project_dir (Batch F lifted it out of Agent runtime
    // into its OWN group — the row renders in the Project pane; the nav pin
    // puts that pane on TOP). --
    await page.getByTestId('settings-nav-project').click();
    await expect(page.getByTestId('settings-row-project_dir')).toBeVisible();
    putCount = 0;
    await page.getByLabel('Project directory value').fill(TARGETS.project_dir);
    await expect(badge('project_dir')).toHaveText('file');
    expect(putCount).toBe(1);

    // -- Agent runtime pane: the seven enterable keys (the secret excluded). --
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The boolean edits through the Switch (D4 — the resolved baseline is the
    // built-in default, so one click moves off it — IMMEDIATELY saving, §9);
    // the rest are text inputs (debounced, §9). Each edit moves off its
    // resolved baseline (a genuine change).
    putCount = 0;
    await page.getByRole('switch', { name: 'High thinking' }).click();
    await page.getByLabel('Default model value').fill(TARGETS.opencode_model);
    await page.getByLabel('OpenCode API URL value').fill(TARGETS.opencode_api_url);
    await page.getByLabel('herdr binary value').fill(TARGETS.herdr_bin);
    await page.getByLabel('Heartbeat timeout (seconds) value').fill(TARGETS.heartbeat_timeout_seconds);
    await page.getByLabel('Stall timeout (seconds) value').fill(TARGETS.stall_timeout_seconds);
    await page.getByLabel('Kanbyte API base value').fill(TARGETS.kanbyte_api_base);

    // All seven badges flip to file IN PLACE (the client-side flip lands with
    // each PUT — the debounced ones auto-wait through their ~1s idle window).
    for (const key of [
        'opencode_model',
        'opencode_api_url',
        'herdr_bin',
        'heartbeat_timeout_seconds',
        'stall_timeout_seconds',
        'high_thinking',
        'kanbyte_api_base',
    ]) {
        await expect(badge(key)).toHaveText('file');
    }
    // ONE PUT per changed field — seven fields, seven PUTs.
    expect(putCount).toBe(7);

    // The secret (D5): listed, valueless, and NOT editable here (no draft
    // control at all) — the coverage counterpart's locked-row assertion.
    const secretRow = page.getByTestId('settings-row-opencode_password');
    await expect(secretRow.getByText('Set via environment')).toBeVisible();
    await expect(secretRow.locator('input, select, button')).toHaveCount(0);

    // -- Agents pane: default_assigned (the choice lists the enabled pool —
    // the pick fires its PUT on change, §9). --
    await page.getByTestId('settings-nav-agents').click();
    await expect(page.getByTestId('settings-row-agent.default_assigned')).toBeVisible();
    putCount = 0;
    await page.getByLabel('Default assigned agent value').selectOption(PROBE_AGENT);
    await expect(badge('agent.default_assigned')).toHaveText('file');
    expect(putCount).toBe(1);

    // -- Developer pane: live_spawn (add-developer-section-deep-links — the
    // Developer group renders LAST; the leg drives the row through ITS pane:
    // nav click → row visible → the Switch (D4) — the change fires the PUT
    // (§9) → badge file). ---
    await page.getByTestId('settings-nav-developer').click();
    await expect(page.getByTestId('settings-row-live_spawn')).toBeVisible();
    putCount = 0;
    // The clean slate above resolved live_spawn to its built-in default
    // (false) — one click moves the switch to the target ('true').
    await page.getByRole('switch', { name: 'Live spawn' }).click();
    await expect(badge('live_spawn')).toHaveText('file');
    expect(putCount).toBe(1);

    // -- The resolved state: every enterable key now reads source=file with the
    // target value (one GET snapshot — the server stays the source of truth). --
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    for (const key of ENTERABLE) {
        const setting = body.settings.find((item) => item.key === key);
        expect(setting?.source, `${key} source`).toBe('file');
        // Booleans resolve to a boolean; the rest to the target string.
        if (key === 'live_spawn' || key === 'high_thinking') {
            expect(setting?.value, `${key} value`).toBe(TARGETS[key] === 'true');
        } else {
            expect(String(setting?.value), `${key} value`).toBe(TARGETS[key]);
        }
    }

    // -- Cleanup: restore the seeded baselines + remove the probe agent (the
    // registry back to its baseline; the shared DB stays clean for the next
    // run). File-tier semantics (add-file-driven-config D4): the file-tier
    // baselines (live_spawn, the shim endpoint, the dead herdr bin) are PUT
    // back through the file — a DELETE would fall to the built-in defaults.
    // The restore is LENIENT: a baseline value may no longer validate (an
    // earlier spec's agent.default_assigned can point at a DELETED registry
    // agent — agent-registry.spec.ts removes its agent after assigning it);
    // a refused restore leaves the key at its default — cleaner than a stale
    // reference, never worse than the baseline. --
    for (const key of ENTERABLE) {
        const base = baselines.get(key);
        if (base?.source === 'file') {
            await apiPut(request, `/api/settings/${key}`, { value: String(base.value) }).catch(() => undefined);
        } else {
            await apiDelete(request, `/api/settings/${key}`).catch(() => undefined);
        }
    }
    await apiDelete(request, `/api/agents/${PROBE_AGENT}`).catch(() => undefined);
});

// -- add-settings-header-controls (design D7) + refine-settings-ux-and-
// prompt-variables item 3: the header's top-right control group — the theme
// toggle + the close-x (furthest right), mirroring the board header's
// theme-then-gear order — with the Kanbyte brand top-left + the muted
// "Settings" label; the "← Board" button is REMOVED and the close-x is the
// SOLE exit. --------------------------------------

test('the header right group renders with the close-x furthest right (row: settings)', async ({ page }) => {
    await page.goto('/settings');
    const header = page.locator('header');

    // Both controls render in the header's right-aligned group (D2).
    const toggle = page.getByTestId('settings-theme-toggle');
    const close = page.getByTestId('settings-close');
    await expect(header.getByTestId('settings-theme-toggle')).toBeVisible();
    await expect(header.getByTestId('settings-close')).toBeVisible();

    // PINNED order (D2 — the board's theme-then-gear): the group holds exactly
    // the two buttons, theme toggle first, close-x FURTHEST right (DOM order
    // + bounding box).
    const group = header.locator('div.ml-auto');
    await expect(group.locator('button')).toHaveCount(2);
    await expect(group.locator('button').nth(0)).toHaveAttribute('data-testid', 'settings-theme-toggle');
    await expect(group.locator('button').nth(1)).toHaveAttribute('data-testid', 'settings-close');
    const toggleBox = await toggle.boundingBox();
    const closeBox = await close.boundingBox();
    expect(toggleBox).not.toBeNull();
    expect(closeBox).not.toBeNull();
    expect(closeBox!.x).toBeGreaterThan(toggleBox!.x);

    // The left side (item 3): the Kanbyte brand (the board header's treatment)
    // top-left + the muted "Settings" page label beside it — and NO "← Board"
    // button anywhere in the header (the close-x is the SOLE exit: the header
    // carries exactly the two right-group buttons).
    await expect(header.getByRole('heading', { name: 'Kanbyte', level: 1 })).toBeVisible();
    await expect(header.getByText('Settings', { exact: true })).toBeVisible();
    await expect(header.getByRole('button', { name: 'Back to the board' })).toHaveCount(0);
    await expect(header.locator('button')).toHaveCount(2);
});

test('the close-x control returns to the board by click and keyboard (row: settings)', async ({ page }) => {
    await page.goto('/settings');

    // Click: the settings page's SOLE exit (item 3 — the "← Board" button is
    // gone) navigates to the board.
    await page.getByTestId('settings-close').click();
    await page.waitForURL('**/');
    await expect(page.getByTestId('open-settings')).toBeVisible();

    // Keyboard activation (a real <button>, D3): focus + Enter does the same.
    await page.goto('/settings');
    await page.getByTestId('settings-close').focus();
    await page.keyboard.press('Enter');
    await page.waitForURL('**/');
    await expect(page.getByTestId('open-settings')).toBeVisible();
});

test('the header theme toggle flips the theme through the existing PUT (row: settings)', async ({ page, request }) => {
    // Idempotent clean slate (reviewer correction — the toggle writes a db
    // override): restore the baseline before AND after the test.
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/settings');
    // Baseline: no override → follow-OS (the Playwright boot renders light).
    await expect(page.locator('html')).not.toHaveClass(/dark/);
    const toggle = page.getByTestId('settings-theme-toggle');
    await expect(toggle).toHaveAttribute('aria-pressed', 'false');

    // The board's contract reused (D4b REVERT — the icon button, the mirror
    // control): optimistic flip + PUT /api/settings/theme (the settings e2e
    // pattern) — aria-pressed IS the dark state (the main board-ui spec's
    // assistive-technology wording), and the .dark class flips with it
    // (applyTheme).
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/theme'),
    );
    await toggle.click();
    const put = await putResponse;
    expect(put.ok()).toBeTruthy();
    // The optimistic write carries the TARGET value (reviewer observation).
    expect(put.request().postDataJSON()).toEqual({ value: 'dark' });
    await expect(toggle).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('html')).toHaveClass(/dark/);

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

// -- refine-settings-prompts-and-stage-models (item 5 — F5): the settings
// header's Live indicator — the board's treatment VERBATIM, IMMEDIATELY AFTER
// the Kanbyte brand (the board's pinned brand → Live order); the page
// subscribes its OWN event stream (the stream is a read-only per-connection
// replay — multi-client tolerated). Additive: the board header's pinned order
// is untouched (the board spec's pins stand). ---------------------------------

test('the settings header shows the Live indicator after the Kanbyte brand (row: settings)', async ({ page }) => {
    await page.goto('/settings');
    const header = page.locator('header');

    // The indicator: the board's title strings + the green dot — connected
    // (the served app's event stream; the auto-wait covers the connect).
    // The dot's class is the SEMANTIC TOKEN (bg-success — the design-system
    // tokenization; the colour meaning is unchanged).
    const live = header.locator('span[title="Live event stream connected"]');
    await expect(live).toBeVisible();
    await expect(live).toContainText('Live');
    await expect(live.locator('span.bg-success')).toBeVisible();

    // IMMEDIATELY AFTER the brand (DOM adjacency — the board's pinned order):
    // the brand's next element sibling IS the indicator.
    const adjacent = await header.evaluate((el) => {
        const brand = el.querySelector('h1');
        const indicator = el.querySelector('span[title="Live event stream connected"]');
        return brand !== null && indicator !== null && brand.nextElementSibling === indicator;
    });
    expect(adjacent).toBeTruthy();

    // The right group is NOT regressed (the two buttons, theme-then-close-x —
    // the header test's pin): the indicator is additive (a span, no button).
    await expect(header.locator('div.ml-auto button')).toHaveCount(2);
});

// -- add-file-driven-config (D3/D8): the config-cache flush — kanbyte.env is
// read ONCE into the process cache; every save writes through, but a HAND
// EDIT only reaches the running app through the Developer group's
// flush-config-cache button (no file watcher). The suite's scratch
// kanbyte.env exists (seeded at the first web request) — the flush re-reads
// it and reports the reload. ---------------------------------------------------

test('the Developer pane flushes the config cache and reports the reload (row: settings)', async ({ page }) => {
    await page.goto('/settings');
    await page.getByTestId('settings-nav-developer').click();

    const block = page.getByTestId('settings-flush-block');
    await expect(block).toBeVisible();

    const postResponse = page.waitForResponse(
        (response) => response.request().method() === 'POST' && response.url().includes('/api/settings/flush-cache'),
    );
    await page.getByTestId('settings-flush-cache').click();
    expect((await postResponse).ok()).toBeTruthy();

    // The report: the file reloaded into the cache (the seeded scratch file is
    // present — never the missing-file branch).
    await expect(page.getByTestId('settings-flush-report')).toContainText('kanbyte.env re-read into the cache');
});

// -- add-stage-prompt-files (tasks 4.1/5.4): the dedicated Prompts section
// (renamed from "Stage prompts" by refine-settings-prompts-and-stage-models
// item 4 — display-only; the testids stay) — nav BEFORE Developer (the
// Developer-last invariant), the six stages in flow order with source badges +
// helper text, Save firing ONE PUT /api/prompts/{stage} (the project file
// written, the badge flips to `project`), and Restore default firing POST
// .../restore-default (the stock lands IN the file — the badge stays
// `project`). The writes ride the prompts parity endpoints (no human-only
// path; no `config_changed` event — the project's git history is the version
// log). -----------------------------------------------------------------------

const PROMPT_STAGES = ['brief', 'spec', 'tasks', 'review', 'test', 'done'];

interface PromptResource {
    stage: string;
    content: string;
    source: string;
    /** The stage's selected model (the F1-A frontmatter `model:` key), null
     *  when unset — refine-settings-prompts-and-stage-models. */
    model: string | null;
}

test('the Prompts section renders before Developer and saves/restores through the parity endpoints (row: settings)', async ({
    page,
    request,
}) => {
    // The section's write doors need project_dir (422 when unset — the
    // prompts live in the project's files). A scratch dir OUTSIDE the repo
    // (D1 isolation); the baseline rides back at the end.
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const projectDirBaseline = baselineBody.settings.find((item) => item.key === 'project_dir');
    const projectDir = mkdtempSync(join(tmpdir(), 'kanbyte-e2e-prompts-'));
    await apiPut(request, '/api/settings/project_dir', { value: projectDir });

    // The stock baseline: every stage resolves from the embedded default
    // (no project files yet) — the restore leg compares against it.
    const promptsBody = await apiGet<{ prompts: PromptResource[] }>(request, '/api/prompts');
    const stockBrief = promptsBody.prompts.find((prompt) => prompt.stage === 'brief');
    expect(stockBrief?.source).toBe('default');

    await page.goto('/settings');

    // The nav shows Prompts BEFORE Developer (the shell test above pins the
    // DOM order; this leg re-asserts it at the text level — the display rename,
    // refine-settings-prompts-and-stage-models item 4: the capability name +
    // testids stay `stage-prompts`, the RENDERED label is "Prompts").
    const navOrder = await page
        .getByRole('navigation', { name: 'Settings sections' })
        .getByRole('button')
        .allTextContents();
    expect(navOrder.indexOf('Prompts')).toBeGreaterThanOrEqual(0);
    expect(navOrder.indexOf('Prompts')).toBeLessThan(navOrder.indexOf('Developer'));

    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');
    await expect(pane.getByRole('heading', { name: 'Prompts', level: 2 })).toBeVisible();

    // The helper text: the file location + the version-control story.
    await expect(pane.getByTestId('settings-pane-description')).toContainText('kanbyte/prompts/');
    await expect(pane.getByTestId('settings-pane-description')).toContainText('Commit these files');

    // The six stages in flow order, each with its source badge — all
    // `default` (no project files yet).
    const rows = pane.getByTestId('stage-prompts-list').locator('li');
    await expect(rows).toHaveCount(6);
    for (const [index, stage] of PROMPT_STAGES.entries()) {
        await expect(rows.nth(index)).toHaveAttribute('data-testid', `stage-prompt-row-${stage}`);
        await expect(pane.getByTestId(`stage-prompt-source-${stage}`)).toHaveText('default');
    }

    // The content edit saves AUTOMATICALLY (§9 — no Save click, no bar): the
    // editor's edit fires ONE debounced PUT /api/prompts/brief (~1s idle) →
    // the project file is written and the badge flips to `project` IN PLACE
    // (auto-waiting through the debounce window).
    const editor = pane.getByTestId('stage-prompt-editor-brief');
    const custom = 'E2E-customized brief prompt — the project file wins.';
    // No per-row Save remains (the edits auto-save).
    await expect(pane.getByTestId('stage-prompt-save-brief')).toHaveCount(0);
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/prompts/brief'),
    );
    await editor.fill(custom);
    expect((await putResponse).ok()).toBeTruthy();
    await expect(pane.getByTestId('stage-prompt-source-brief')).toHaveText('project');
    // The per-field indicator greens the row (§9.3).
    await expect(pane.getByTestId('stage-prompt-save-status-brief')).toHaveText('Saved');
    const savedBody = await apiGet<{ prompt: PromptResource }>(request, '/api/prompts/brief');
    expect(savedBody.prompt.content).toBe(custom);
    expect(savedBody.prompt.source).toBe('project');

    // Restore default: gated behind the destructive-act confirmation (item 2)
    // — the dialog names the stage + the overwrite; confirming fires ONE POST
    // .../restore-default → the stock content lands IN the project file (the
    // file remains — the badge reads `project`), and the editor shows the
    // restored stock.
    const postResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' && response.url().includes('/api/prompts/brief/restore-default'),
    );
    await pane.getByTestId('stage-prompt-restore-brief').click();
    await pane
        .getByTestId('stage-prompt-restore-confirm-brief')
        .getByRole('button', { name: 'Overwrite with stock' })
        .click();
    expect((await postResponse).ok()).toBeTruthy();
    await expect(pane.getByTestId('stage-prompt-source-brief')).toHaveText('project');
    const restoredBody = await apiGet<{ prompt: PromptResource }>(request, '/api/prompts/brief');
    expect(restoredBody.prompt.content).toBe(stockBrief?.content);
    expect(restoredBody.prompt.source).toBe('project');
    await expect(editor).toHaveValue(String(stockBrief?.content));

    // Cleanup: the project_dir baseline rides back (file-tier semantics: a
    // file-tier baseline PUTs back, anything else DELETEs); the scratch dir
    // goes with it.
    if (projectDirBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/project_dir', {
            value: String(projectDirBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
    rmSync(projectDir, { recursive: true, force: true });
});

// -- refine-settings-prompts-and-stage-models (task 5.5): the per-stage MODEL
// selector — every stage row carries one ("Use default" + the discovered
// models from the SHARED page-level GET /api/models fetch — no second fetch);
// under §9's auto-save the pick fires its PUT IMMEDIATELY and the content edit
// its DEBOUNCED PUT (each {content, model} — the whole-file write; the model
// dimension rides along); the selector reflects the persisted model; Restore
// default (F3-i) PRESERVES the model; "Use default" saves model null; the
// Cancel affordance is REMOVED with the bar (no drafts accumulate to discard).
// The e2e environment's discovery is degraded (no /api/models route), so the
// leg injects the listing at the network edge (the suite's fault-injection
// family — the long-name test's pattern). -------------------------------------

test('the Prompts pane saves the per-stage model and Restore preserves it (row: settings)', async ({
    page,
    request,
}) => {
    // The section's write doors need project_dir (422 when unset); a scratch
    // dir OUTSIDE the repo (D1 isolation); the baseline rides back at the end.
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const projectDirBaseline = baselineBody.settings.find((item) => item.key === 'project_dir');
    const projectDir = mkdtempSync(join(tmpdir(), 'kanbyte-e2e-stage-model-'));
    await apiPut(request, '/api/settings/project_dir', { value: projectDir });

    // The stock baseline: the restore leg compares against it.
    const promptsBody = await apiGet<{ prompts: PromptResource[] }>(request, '/api/prompts');
    const stockBrief = promptsBody.prompts.find((prompt) => prompt.stage === 'brief');
    expect(stockBrief?.source).toBe('default');

    const MODEL = 'llama-local/qwen4-35b-a3b-strata';
    await page.route('**/api/models', async (route) => {
        await route.fulfill({
            status: 200,
            contentType: 'application/json',
            body: JSON.stringify({
                models: [{ providerID: 'llama-local', modelID: 'qwen4-35b-a3b-strata', name: 'Strata' }],
                default: null,
                location: null,
                warning: null,
            }),
        });
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');

    // EVERY stage row carries the model selector: "Use default" first (the
    // fall-through — always present) + the discovered model; unset to start.
    for (const stage of PROMPT_STAGES) {
        const selector = pane.getByTestId(`stage-prompt-model-${stage}`);
        await expect(selector).toBeVisible();
        // The owner-directed "Agent" label (fold-in — no-delta): VISIBLE text
        // immediately preceding the select — "Use default" reads as "use the
        // default agent". The OPTIONS themselves are unchanged (asserted below).
        await expect(selector.locator('xpath=preceding-sibling::span[1]')).toHaveText('Agent');
        const options = selector.locator('option');
        await expect(options).toHaveCount(2);
        await expect(options.nth(0)).toHaveText('Use default');
        await expect(options.nth(1)).toHaveText('Strata (llama-local/qwen4-35b-a3b-strata)');
        await expect(selector).toHaveValue('');
    }

    // The two dimensions save on their own triggers (§9): the model pick
    // fires its PUT IMMEDIATELY (a select — {content: the resolved stock,
    // model: the pick}; the model rides the file's frontmatter), then the
    // content edit fires its DEBOUNCED PUT (~1s idle — {content: the edit,
    // model: the persisted pick}; the whole-file write).
    const briefSelector = pane.getByTestId('stage-prompt-model-brief');
    const modelPut = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/prompts/brief'),
    );
    await briefSelector.selectOption(MODEL);
    expect((await modelPut).ok()).toBeTruthy();
    expect((await modelPut).request().postDataJSON()).toEqual({ content: String(stockBrief?.content), model: MODEL });

    const contentPut = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/prompts/brief'),
    );
    await pane.getByTestId('stage-prompt-editor-brief').fill('Model-picked brief content.');
    expect((await contentPut).ok()).toBeTruthy();
    expect((await contentPut).request().postDataJSON()).toEqual({
        content: 'Model-picked brief content.',
        model: MODEL,
    });

    // The persisted model + content ride the wire (content = the BODY — the
    // frontmatter stripped; model served separately) + the selector reflects
    // the persisted model after the post-save reload.
    const savedBody = await apiGet<{ prompt: PromptResource }>(request, '/api/prompts/brief');
    expect(savedBody.prompt.content).toBe('Model-picked brief content.');
    expect(savedBody.prompt.model).toBe(MODEL);
    expect(savedBody.prompt.source).toBe('project');
    await expect(briefSelector).toHaveValue(MODEL);

    // Restore default (F3-i — CONTENT-ONLY): the stock content lands IN the
    // file and the model selection SURVIVES (the selector keeps the pick).
    const postResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' && response.url().includes('/api/prompts/brief/restore-default'),
    );
    await pane.getByTestId('stage-prompt-restore-brief').click();
    await pane
        .getByTestId('stage-prompt-restore-confirm-brief')
        .getByRole('button', { name: 'Overwrite with stock' })
        .click();
    expect((await postResponse).ok()).toBeTruthy();
    const restoredBody = await apiGet<{ prompt: PromptResource }>(request, '/api/prompts/brief');
    expect(restoredBody.prompt.content).toBe(stockBrief?.content);
    expect(restoredBody.prompt.model).toBe(MODEL);
    await expect(briefSelector).toHaveValue(MODEL);
    await expect(pane.getByTestId('stage-prompt-editor-brief')).toHaveValue(String(stockBrief?.content));

    // Unset: "Use default" fires its PUT IMMEDIATELY (§9) with model null —
    // and the unchanged content dimension rides its resolved value (the
    // post-restore prop: the stock).
    const unsetPut = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/prompts/brief'),
    );
    await briefSelector.selectOption('');
    expect((await unsetPut).request().postDataJSON()).toEqual({ content: String(stockBrief?.content), model: null });
    const unsetBody = await apiGet<{ prompt: PromptResource }>(request, '/api/prompts/brief');
    expect(unsetBody.prompt.model).toBeNull();
    await expect(briefSelector).toHaveValue('');

    // The Cancel affordance is REMOVED with the bar (§9 — no accumulated
    // drafts to discard under auto-save): no settings-cancel/settings-save
    // control exists anywhere, and a re-pick fires exactly ONE PUT (the
    // immediate contract) with the selector holding the pick.
    await expect(page.getByTestId('settings-cancel')).toHaveCount(0);
    await expect(page.getByTestId('settings-save')).toHaveCount(0);
    const repickPut = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/prompts/brief'),
    );
    await briefSelector.selectOption(MODEL);
    expect((await repickPut).ok()).toBeTruthy();
    await expect(briefSelector).toHaveValue(MODEL);

    // Cleanup: the project_dir baseline rides back + the scratch dir goes.
    if (projectDirBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/project_dir', {
            value: String(projectDirBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
    rmSync(projectDir, { recursive: true, force: true });
    await page.unroute('**/api/models');
});

// -- refine-settings-ux-and-prompt-variables (task 2.2): the Prompts pane
// carries the variables reference — the three variables (token, meaning,
// category), how-to-include examples, the unknown-token passthrough rule, and
// the "only these three exist" note. Static client content (no server prop,
// no endpoint); the READ paths keep serving the raw template (the boundary is
// pinned cargo-side in tests/api_prompts.rs). --------------------------------

test('the Prompts pane carries the variables reference (row: settings)', async ({ page }) => {
    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');

    // The reference renders in the pane (collapsed by default — open it).
    const reference = pane.getByTestId('stage-prompt-variables');
    await expect(reference).toBeVisible();
    await pane.getByTestId('stage-prompt-variables-summary').click();
    const body = pane.getByTestId('stage-prompt-variables-body');
    await expect(body).toBeVisible();

    // All three variables with their tokens + categories.
    await expect(body).toContainText('{ticket_ref}');
    await expect(body).toContainText('substituted at delivery');
    await expect(body).toContainText('{todo_id}');
    await expect(body).toContainText('literal — runtime');
    await expect(body).toContainText('{ROLE}');
    await expect(body).toContainText('literal — roster naming');

    // How-to-include examples + the passthrough rule + the "only these three"
    // note.
    await expect(body).toContainText('/api/tickets/{ticket_ref}');
    await expect(body).toContainText('PATCH /api/todos/{todo_id}/status');
    await expect(body).toContainText('pass through literally');
    await expect(body).toContainText('Only these three variables exist');
});

// -- refine-settings-ux-and-prompt-variables (task 3.4): the destructive-act
// confirmations — Restore default + Clear override each open the dialog;
// dismissal (Cancel / outside click / Escape) makes NO call and emits NO
// event (settings events are ticketless — the no-request assertion IS the
// no-event proof, the suite's convention); confirming fires the endpoint and
// the action lands (the confirm legs ride the existing save/restore/clear
// specs); failure toasts through the shared channel and the dialog STAYS open
// for correction. --------------------------------------------------------------

test('the Restore default confirmation opens and every dismissal is inert (row: settings)', async ({
    page,
    request,
}) => {
    // A scratch project_dir (the row reads `default` — the empty dir resolves
    // stock); the baseline rides back at the end (the existing prompts spec's
    // discipline).
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const projectDirBaseline = baselineBody.settings.find((item) => item.key === 'project_dir');
    const projectDir = mkdtempSync(join(tmpdir(), 'kanbyte-e2e-restore-confirm-'));
    await apiPut(request, '/api/settings/project_dir', { value: projectDir });

    // Track POSTs — dismissal must issue NONE (and with no request, no event).
    const posts: string[] = [];
    page.on('request', (req) => {
        if (req.method() === 'POST' && req.url().includes('/api/prompts/')) posts.push(req.url());
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');

    // The trigger opens the confirmation dialog: it names the stage + states
    // the CONTENT overwrite + the PRESERVED model selection (F3-i) + the
    // no-undo story for the content (with the honest git note).
    await pane.getByTestId('stage-prompt-restore-brief').click();
    const dialog = pane.getByTestId('stage-prompt-restore-confirm-brief');
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText('Restore the brief prompt?');
    await expect(dialog).toContainText('OVERWRITTEN');
    await expect(dialog).toContainText('model selection is PRESERVED');
    await expect(dialog).toContainText('no undo in-app');

    // Escape dismisses — no call, dialog gone.
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);

    // Cancel dismisses — no call.
    await pane.getByTestId('stage-prompt-restore-brief').click();
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toHaveCount(0);

    // Outside click dismisses — no call.
    await pane.getByTestId('stage-prompt-restore-brief').click();
    await pane.getByRole('heading', { name: 'Prompts', level: 2 }).click();
    await expect(dialog).toHaveCount(0);

    // No request fired; the state is unchanged (the badge still reads
    // `default` — no project file was written).
    expect(posts).toEqual([]);
    await expect(pane.getByTestId('stage-prompt-source-brief')).toHaveText('default');

    // Cleanup: the project_dir baseline rides back.
    if (projectDirBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/project_dir', {
            value: String(projectDirBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
    rmSync(projectDir, { recursive: true, force: true });
});

test('the Restore default failure toasts and keeps the dialog open (row: settings)', async ({ page, request }) => {
    // The GENUINE refusal (no mocked backend — the suite's failure pattern):
    // with project_dir UNSET the restore door 422s ("the project_dir setting
    // is unset — stage prompts live in the project's files").
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const projectDirBaseline = baselineBody.settings.find((item) => item.key === 'project_dir');
    await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);

    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');
    await pane.getByTestId('stage-prompt-restore-brief').click();
    const dialog = pane.getByTestId('stage-prompt-restore-confirm-brief');
    await dialog.getByRole('button', { name: 'Overwrite with stock' }).click();

    // The refusal toasts through the shared channel (the API's message
    // verbatim); the dialog STAYS open for correction; the state is unchanged.
    await expect(page.getByTestId('action-toasts')).toContainText('project_dir');
    await expect(dialog).toBeVisible();
    await expect(pane.getByTestId('stage-prompt-source-brief')).toHaveText('default');

    // Cleanup: the project_dir baseline rides back.
    if (projectDirBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/project_dir', {
            value: String(projectDirBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
});

test('the Clear override confirmation opens and every dismissal is inert (row: settings)', async ({
    page,
    request,
}) => {
    // A file-tier row to clear: the theme override rides the API (the Clear
    // override control renders only while source=file).
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
    await apiPut(request, '/api/settings/theme', { value: 'dark' });

    // Track DELETEs — dismissal must issue NONE (and with no request, no
    // config_changed event).
    const deletes: string[] = [];
    page.on('request', (req) => {
        if (req.method() === 'DELETE') deletes.push(req.url());
    });

    await page.goto('/settings');
    // Appearance is the default section — the theme row renders there.
    await expect(page.getByTestId('settings-row-theme').locator('span[title*="tier"]')).toHaveText('file');

    // The trigger opens the confirmation dialog: it names the key + states the
    // kanbyte.env entry's removal + the fallback + the manual re-entry (no
    // in-app undo).
    await page.getByTestId('settings-clear-theme').click();
    const dialog = page.getByTestId('settings-clear-confirm-theme');
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText('Clear the override for theme?');
    await expect(dialog).toContainText('REMOVED');
    await expect(dialog).toContainText('falls back to the built-in default');
    await expect(dialog).toContainText('no in-app undo');

    // Escape dismisses — no call, dialog gone.
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);

    // Cancel dismisses — no call.
    await page.getByTestId('settings-clear-theme').click();
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toHaveCount(0);

    // Outside click dismisses — no call.
    await page.getByTestId('settings-clear-theme').click();
    await page.getByRole('heading', { name: 'Appearance', level: 2 }).click();
    await expect(dialog).toHaveCount(0);

    // No request fired; the state is unchanged (the entry stands — the badge
    // still reads `file`).
    expect(deletes).toEqual([]);
    await expect(page.getByTestId('settings-row-theme').locator('span[title*="tier"]')).toHaveText('file');

    // Cleanup: the theme entry rides back to the default tier.
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

test('the Clear override failure toasts and keeps the dialog open (row: settings)', async ({ page, request }) => {
    // The theme override rides the API (the row renders source=file).
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
    await apiPut(request, '/api/settings/theme', { value: 'dark' });

    // DELETE has no UI-reachable genuine refusal (the clear is idempotent —
    // no invalid input, the key always parses), so this leg injects a
    // TRANSIENT server failure at the network edge: everything downstream is
    // real (the request path, performAction, the shared toast channel, the
    // dialog state). The app under test stays the real served binary.
    await page.route('**/api/settings/theme', async (route) => {
        if (route.request().method() === 'DELETE') {
            await route.fulfill({
                status: 500,
                contentType: 'application/json',
                body: JSON.stringify({ message: 'the kanbyte.env write failed' }),
            });
        } else {
            await route.continue();
        }
    });

    await page.goto('/settings');
    await page.getByTestId('settings-clear-theme').click();
    const dialog = page.getByTestId('settings-clear-confirm-theme');
    await dialog.getByRole('button', { name: 'Remove the entry' }).click();

    // The refusal toasts through the shared channel (the API's message
    // verbatim); the dialog STAYS open for correction; the entry stands.
    await expect(page.getByTestId('action-toasts')).toContainText('the kanbyte.env write failed');
    await expect(dialog).toBeVisible();
    await expect(page.getByTestId('settings-row-theme').locator('span[title*="tier"]')).toHaveText('file');

    // Cleanup: unroute + the theme entry rides back to the default tier.
    await page.unroute('**/api/settings/theme');
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

// -- refine-settings-ux-and-prompt-variables (task 5.2): the model select
// overflow — a native select sizes its CLOSED width to its longest option; a
// long discovered-model name must never push the control past the card. The
// fix: min-w-0 + a max-w bound + truncation (the open dropdown + the title
// keep the full option text). ---------------------------------------------------

test('a long discovered-model name never overflows the Agent runtime pane (row: settings)', async ({
    page,
    request,
}) => {
    // The screenshot's failure case: a NARROW viewport (below the md
    // breakpoint — the stacked layout; the pane is the card the select must
    // not exceed).
    await page.setViewportSize({ width: 700, height: 900 });

    // The baseline (§9 — the pick now fires its PUT on change, so the entry
    // it writes rides back at the end: the suite's restore discipline).
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const modelBaseline = baselineBody.settings.find((item) => item.key === 'opencode_model');

    // The failure case: a discovery listing carrying a LONG model name — the
    // picker's options would size the closed select past the card edge. The
    // e2e shim has no /api/model route (the setup spec pins the degraded-
    // warning leg on it), so this leg injects the listing at the network edge
    // (the same fault-injection family as the Clear-failure leg): everything
    // downstream — the picker render, the flex row, the constraint — is the
    // real served app.
    const longName =
        'Qwen4 35B A3B Strata — the fastest model running on this node right now, benchmarked at 83 tokens per second (llama-local/qwen4-35b-a3b-strata)';
    await page.route('**/api/models', async (route) => {
        await route.fulfill({
            status: 200,
            contentType: 'application/json',
            body: JSON.stringify({
                models: [{ providerID: 'llama-local', modelID: 'qwen4-35b-a3b-strata', name: longName }],
                default: null,
                location: null,
                warning: null,
            }),
        });
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // Pick the long model — the closed select now carries the long text.
    const picker = page.getByTestId('settings-model-picker');
    await picker.selectOption('llama-local/qwen4-35b-a3b-strata');
    await expect(picker).toHaveValue('llama-local/qwen4-35b-a3b-strata');

    // The closed control stays inside its bound (max-w-64 = 16rem = 256px —
    // the truncation keeps the visible text within it).
    const box = await picker.boundingBox();
    expect(box).not.toBeNull();
    expect(box!.width).toBeLessThanOrEqual(257);

    // NO horizontal overflow on the pane: scrollWidth ≤ clientWidth — the
    // constrained select never exceeds the card (the pinned no-overflow check).
    const pane = page.getByTestId('settings-pane-agent-runtime');
    const overflow = await pane.evaluate((el) => el.scrollWidth - el.clientWidth);
    expect(overflow).toBeLessThanOrEqual(0);

    await page.unroute('**/api/models');

    // The baseline restored (file-tier semantics: the seeded baseline PUTs
    // back; anything else DELETEs).
    if (modelBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/opencode_model', { value: String(modelBaseline.value) }).catch(
            () => undefined,
        );
    } else {
        await apiDelete(request, '/api/settings/opencode_model').catch(() => undefined);
    }
});

// -- surface-model-retrieval-failures (owner directive 2026-12-29): the
// model-retrieval failure surfacing — a failed/empty `GET /api/models`
// surfaces a REFRESH ICON beside each affected dropdown + amber text beneath
// ("Error: {status-code}. No models found. Refresh to try again." — the
// warning-text token, the owner's literal template; {status-code} the
// retrieval's ACTUAL HTTP status) on BOTH dropdown families (the settings-row
// picker + the stage-prompt selectors). The icon retries IN PLACE (no
// full-page refresh); success populates + clears. The graceful fallbacks
// (manual entry / "Use default") stay throughout — never a dead end. The
// suite's fault-injection family (page.route at the network edge) carries the
// failure legs — the real served app renders the surfacing. ---------------

const MODELS_RETRIEVED_BODY = {
    models: [{ providerID: 'llama-local', modelID: 'qwen4-35b-a3b-strata', name: 'Qwen4 Strata' }],
    default: null,
    location: null,
    warning: null,
};

// The ONE general degradation copy (Batch 2 decision 10 — the owner's
// typo-corrected wording; the backend sends it for EVERY degradation mode).
const GENERAL_MODEL_WARNING =
    'The model list cannot be retrieved at this time. Refresh the list to try again, or check the OpenCode API URL is valid.';

test('a failed model retrieval surfaces the error + refresh on BOTH dropdown families and retries in place (row: settings)', async ({
    page,
}) => {
    // The first TWO calls fail (500): the initial mount fetch + the bounded
    // landing retry (Batch 2 decision 12 — the auto-retry would otherwise
    // consume the success and clear the error before this leg's assertions).
    // Later calls: the models (the MANUAL retry the leg exercises).
    let attempts = 0;
    await page.route('**/api/models', async (route) => {
        attempts += 1;
        if (attempts <= 2) {
            await route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
        } else {
            await route.fulfill({
                status: 200,
                contentType: 'application/json',
                body: JSON.stringify(MODELS_RETRIEVED_BODY),
            });
        }
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The settings-row picker: a hard failure hides the picker (no models to
    // pick) — the refresh icon stands beside the manual entry + the amber
    // error beneath reads the ACTUAL status.
    const errorMessage = page.getByTestId('settings-model-error');
    await expect(errorMessage).toBeVisible();
    await expect(errorMessage).toHaveText('Error: 500. No models found. Refresh to try again.');
    await expect(page.getByTestId('settings-model-refresh')).toBeVisible();
    // The fallback stays (never a dead end): the manual entry is present.
    await expect(page.getByLabel('Default model value')).toBeVisible();

    // The stage-prompt selectors carry the SAME surfacing (ONE shared fetch
    // feeds every dropdown — task 2.2: today these show NO warning).
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');
    await expect(pane.getByTestId('stage-prompt-model-error-brief')).toHaveText(
        'Error: 500. No models found. Refresh to try again.',
    );
    await expect(pane.getByTestId('stage-prompt-model-refresh-brief')).toBeVisible();
    // "Use default" stays on the selector (the fall-through rung).
    await expect(
        pane.getByTestId('stage-prompt-model-brief').locator('option', { hasText: 'Use default' }),
    ).toHaveCount(1);

    // The retry: pressing the icon re-runs the retrieval IN PLACE — no
    // full-page refresh (the document-request counter stands at zero); the
    // success populates the dropdown + clears the error + icon (task 2.3).
    let documentNavigations = 0;
    page.on('request', (req) => {
        if (req.resourceType() === 'document') {
            documentNavigations += 1;
        }
    });
    await pane.getByTestId('stage-prompt-model-refresh-brief').click();
    await expect(pane.getByTestId('stage-prompt-model-error-brief')).toHaveCount(0);
    await expect(pane.getByTestId('stage-prompt-model-refresh-brief')).toHaveCount(0);
    // The selector populated with the retried models ("Use default" + the
    // discovered model).
    await expect(pane.getByTestId('stage-prompt-model-brief').locator('option')).toHaveCount(2);
    // The settings-row side recovered too (the shared outcome): the picker
    // stands + the error is gone (the nav click is client state — no
    // document request).
    await page.getByTestId('settings-nav-agent-runtime').click();
    await expect(page.getByTestId('settings-model-error')).toHaveCount(0);
    await expect(page.getByTestId('settings-model-refresh')).toHaveCount(0);
    await expect(page.getByTestId('settings-model-picker')).toBeVisible();
    expect(documentNavigations).toBe(0);

    await page.unroute('**/api/models');
});

test('an empty model listing surfaces the error with its status, coexists with the passive warning, and retries (row: settings)', async ({
    page,
}) => {
    // The first TWO calls carry the graceful ladder's common mode — 200 +
    // empty listing + the GENERAL warning (Batch 2 decision 10; the endpoint
    // NEVER errors server-side for this case): the initial mount fetch + the
    // bounded landing retry (decision 12 — the auto-retry must also hit the
    // empty mode, or the error clears before this leg's assertions). Later
    // calls: the models (the MANUAL retry the leg exercises).
    let attempts = 0;
    await page.route('**/api/models', async (route) => {
        attempts += 1;
        if (attempts <= 2) {
            await route.fulfill({
                status: 200,
                contentType: 'application/json',
                body: JSON.stringify({
                    models: [],
                    default: null,
                    location: null,
                    warning: GENERAL_MODEL_WARNING,
                }),
            });
        } else {
            await route.fulfill({
                status: 200,
                contentType: 'application/json',
                body: JSON.stringify(MODELS_RETRIEVED_BODY),
            });
        }
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The amber error reads the ACTUAL status — 200 (the faithful owner
    // literal: the common failure mode IS a 200 empty listing; models.rs
    // always 200s this leg).
    await expect(page.getByTestId('settings-model-error')).toHaveText(
        'Error: 200. No models found. Refresh to try again.',
    );
    await expect(page.getByTestId('settings-model-refresh')).toBeVisible();
    // COEXIST (the recorded decision): the passive settings-model-warning
    // text still renders alongside — its diagnostic stays (task 2.4).
    await expect(page.getByTestId('settings-model-warning')).toContainText('The model list cannot be retrieved');
    // The manual entry stays (never a dead end).
    await expect(page.getByLabel('Default model value')).toBeVisible();

    // The retry: the picker populates + the error + icon clear; the passive
    // warning rides the fresh body (its warning is null → it clears with it).
    await page.getByTestId('settings-model-refresh').click();
    await expect(page.getByTestId('settings-model-error')).toHaveCount(0);
    await expect(page.getByTestId('settings-model-refresh')).toHaveCount(0);
    await expect(page.getByTestId('settings-model-picker')).toBeVisible();
    await expect(page.getByTestId('settings-model-warning')).toHaveCount(0);
    // The fallback still stands after recovery.
    await expect(page.getByLabel('Default model value')).toBeVisible();

    await page.unroute('**/api/models');
});

// -- surface-model-retrieval-failures BATCH 2 (owner feedback 2026-12-30):
// the bounded landing retry (design decisions 12-14) + the general warning
// copy (decisions 9-11). The retry is SETTINGS-PAGE-ONLY (decision 13 — the
// wizard's own fetch path carries no retry; structural), fires at most ONCE
// per page load (after the INITIAL mount fetch fails), and a failed retry is
// TERMINAL (no periodic/cascading re-fetch; the manual refresh stays
// unbounded — an explicit click is the user's agency). Spawn-off throughout.
// The 4.5(a)+(b) facets share one route state (every call fails) — they ride
// ONE leg (the terminal state IS the exactly-once state). --------------------------------

test('the landing retry fires exactly once and its failure is terminal — no loop (Batch 2 4.5a/b)', async ({
    page,
}) => {
    // EVERY call fails (500): the initial mount fetch + the one automatic
    // retry — and NOTHING after (the no-loop guarantee).
    let attempts = 0;
    await page.route('**/api/models', async (route) => {
        attempts += 1;
        await route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The amber error stands (the initial failure set it; the failed retry
    // leaves it TERMINAL) + the refresh icon (the user's unbounded path).
    await expect(page.getByTestId('settings-model-error')).toHaveText(
        'Error: 500. No models found. Refresh to try again.',
    );
    await expect(page.getByTestId('settings-model-refresh')).toBeVisible();

    // EXACTLY ONE automatic retry (initial + 1 = 2 requests) — and the
    // counter stands at 2 through a settle window: the retry NEVER retries
    // itself (a cascade would fire within ms of the second failure). The
    // retry is IN PLACE (the Batch 1 leg's discriminator): the listener is
    // registered AFTER the goto, so only post-mount document navigations
    // count (the goto's own document request is not a retry artifact).
    await expect.poll(() => attempts).toBe(2);
    let documentNavigations = 0;
    page.on('request', (req) => {
        if (req.resourceType() === 'document') {
            documentNavigations += 1;
        }
    });
    await page.waitForTimeout(750);
    expect(attempts).toBe(2);
    expect(documentNavigations).toBe(0);

    await page.unroute('**/api/models');
});

test('the landing retry succeeds on the second attempt — the error clears without a click (Batch 2 4.5c)', async ({
    page,
}) => {
    // First call fails (500); the automatic retry carries the models — the
    // SAVED CLICK (the owner's ask): the success path rides without user action.
    let attempts = 0;
    await page.route('**/api/models', async (route) => {
        attempts += 1;
        if (attempts === 1) {
            await route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
        } else {
            await route.fulfill({
                status: 200,
                contentType: 'application/json',
                body: JSON.stringify(MODELS_RETRIEVED_BODY),
            });
        }
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The settings-row side: the SAME success path as a manual retry — the
    // picker stands + the error + icon clear (no click happened).
    await expect(page.getByTestId('settings-model-error')).toHaveCount(0);
    await expect(page.getByTestId('settings-model-refresh')).toHaveCount(0);
    await expect(page.getByTestId('settings-model-picker')).toBeVisible();
    expect(attempts).toBe(2);

    // The stage selectors recovered too (the shared outcome — both dropdown
    // families populate from the ONE fetch).
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');
    await expect(pane.getByTestId('stage-prompt-model-error-brief')).toHaveCount(0);
    await expect(pane.getByTestId('stage-prompt-model-refresh-brief')).toHaveCount(0);
    await expect(pane.getByTestId('stage-prompt-model-brief').locator('option')).toHaveCount(2);

    await page.unroute('**/api/models');
});

test('after the terminal error, a manual refresh re-fetches once — never an auto-chain (Batch 2 4.5d)', async ({
    page,
}) => {
    // Every call fails: the landing sequence ends terminal at 2 requests.
    let attempts = 0;
    await page.route('**/api/models', async (route) => {
        attempts += 1;
        await route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();
    await expect(page.getByTestId('settings-model-error')).toBeVisible();
    await expect.poll(() => attempts).toBe(2);

    // The EXPLICIT click = ONE re-fetch (the user's agency) — and the failed
    // manual click does NOT auto-retry (no chain beyond the click: the
    // counter stands at 3 through a settle window).
    await page.getByTestId('settings-model-refresh').click();
    await expect.poll(() => attempts).toBe(3);
    await page.waitForTimeout(750);
    expect(attempts).toBe(3);
    await expect(page.getByTestId('settings-model-error')).toBeVisible();

    await page.unroute('**/api/models');
});

test('the passive warning carries the GENERAL copy — the real served degradation, no directory talk, no doubling (Batch 2 4.5e)', async ({
    page,
}) => {
    // NO injection: the e2e shim carries no /api/model route (the same
    // graceful-ladder basis as the setup wizard's warning leg — setup.spec.ts),
    // so the SERVED app degrades for real: the backend's general copy rides
    // the 200 empty listing end-to-end (the cargo leg pins the string; this
    // leg pins it AS RENDERED — no directory talk, no doubled sentence).
    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The FULL passive-warning text: the general copy + the UI's manual-entry
    // suffix EXACTLY ONCE — the exact-content pin kills both the directory
    // talk and any doubling (the backend's manual-entry clause is gone —
    // decision 11).
    await expect(page.getByTestId('settings-model-warning')).toHaveText(
        `${GENERAL_MODEL_WARNING} Manual entry stays available — type providerID/modelID above.`,
    );
    // The amber error rides alongside (the coexist call — decision 15): the
    // real degradation is the 200 empty-listing mode (the shim 404s the model
    // routes; the endpoint NEVER errors server-side).
    await expect(page.getByTestId('settings-model-error')).toHaveText(
        'Error: 200. No models found. Refresh to try again.',
    );
});

// -- refine-settings-ux-and-prompt-variables §9 (save-behaviour
// unification): the sticky action bar is REMOVED — these pins cover its
// replacement contract: (a) NO sticky Save/Cancel bar remains at any scroll
// position (the MODIFIED requirement's scenario), and (b) the Prompts pane's
// debounced auto-save (one PUT per changed stage — the registry side rides the
// "every enterable key" + partial-failure legs above). No config_changed for
// prompt writes — the cargo side pins the no-event leg (tests/api_prompts.rs).
// ---------------------------------------------------------------------------

test('no sticky save bar remains at any scroll position (row: settings)', async ({ page }) => {
    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');

    // The pane is LONG (six eight-row editors) — the page scrolls.
    await expect(pane.getByTestId('stage-prompt-row-done')).toBeVisible();

    // TOP of the scroll: no action bar anywhere (§9 — the bar is REMOVED;
    // every save is automatic and per-field).
    await expect(page.getByTestId('settings-action-bar')).toHaveCount(0);
    await expect(page.getByTestId('settings-save')).toHaveCount(0);
    await expect(page.getByTestId('settings-cancel')).toHaveCount(0);

    // BOTTOM of the scroll: still none (the absence is placement-agnostic).
    const scrolled = await page.evaluate(() => {
        window.scrollTo(0, document.documentElement.scrollHeight);
        return window.scrollY > 0;
    });
    expect(scrolled).toBeTruthy();
    await expect(page.getByTestId('settings-action-bar')).toHaveCount(0);
    await expect(page.getByTestId('settings-save')).toHaveCount(0);
    await expect(page.getByTestId('settings-cancel')).toHaveCount(0);
});

test('the Prompts pane saves debounced — one PUT per changed stage (row: settings)', async ({ page, request }) => {
    // The section's write doors need project_dir (422 when unset); a scratch
    // dir OUTSIDE the repo (D1 isolation); the baseline rides back at the end.
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const projectDirBaseline = baselineBody.settings.find((item) => item.key === 'project_dir');
    const projectDir = mkdtempSync(join(tmpdir(), 'kanbyte-e2e-debounced-'));
    await apiPut(request, '/api/settings/project_dir', { value: projectDir });

    // The PUT counter (§9 — the edits fire the PUTs): ONE per changed stage.
    let putCount = 0;
    page.on('request', (req) => {
        if (req.method() === 'PUT' && req.url().includes('/api/prompts/')) {
            putCount += 1;
        }
    });

    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');

    // Two edited stages — no per-row Save remains, and no bar: each editor's
    // edit fires its OWN debounced PUT (~1s idle, §9). Both badges flip to
    // `project` IN PLACE (auto-waiting through the debounce windows).
    await expect(pane.getByTestId('stage-prompt-save-brief')).toHaveCount(0);
    await pane.getByTestId('stage-prompt-editor-brief').fill('Debounced brief — one PUT.');
    await pane.getByTestId('stage-prompt-editor-spec').fill('Debounced spec — one PUT.');
    await expect(pane.getByTestId('stage-prompt-source-brief')).toHaveText('project');
    await expect(pane.getByTestId('stage-prompt-source-spec')).toHaveText('project');
    expect(putCount).toBe(2);

    // Every edit saves on its own trigger (§9 — no bulk Save): the review
    // stage's edit fires its PUT too (the counter stands at three; the saved
    // stages are untouched).
    await pane.getByTestId('stage-prompt-editor-review').fill('Debounced review — its own PUT.');
    await expect(pane.getByTestId('stage-prompt-source-review')).toHaveText('project');
    expect(putCount).toBe(3);

    // Cleanup: the project_dir baseline rides back + the scratch dir goes.
    if (projectDirBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/project_dir', {
            value: String(projectDirBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
    rmSync(projectDir, { recursive: true, force: true });
});

// -- refine-settings-ux-and-prompt-variables §10 (save-feedback fade, the
// owner's cycle-2 directive): the indicator lifecycle — GREEN "Saved" fades
// out + auto-dismisses ~3s after landing (BOTH row types — one SaveStatus
// component); RED (failure + the API's message) is the EXCEPTION and MUST
// STAY: no fade, no timer, NO clear-on-edit — it survives the correction edit
// until the field's NEXT save lands (success → green → fades; further failure
// → the new message → persists). The pins are DETACHMENT-based
// (toHaveCount(0)) — Playwright counts an opacity:0 element as VISIBLE, so a
// visibility-only pin would NOT prove dismissal (task 10.2). ----------------------------------------------------------------

test('the green saved indicator fades and detaches ~3s after landing — both row types (row: settings)', async ({
    page,
    request,
}) => {
    // The prompts pane's write doors need project_dir (422 when unset); a
    // scratch dir OUTSIDE the repo (D1 isolation); the baseline rides back at
    // the end.
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const projectDirBaseline = baselineBody.settings.find((item) => item.key === 'project_dir');
    const projectDir = mkdtempSync(join(tmpdir(), 'kanbyte-e2e-fade-'));
    await apiPut(request, '/api/settings/project_dir', { value: projectDir });

    // Idempotent clean slate for the config-row leg (the built-in default —
    // the switch renders that state; the flip below is a genuine change).
    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);

    await page.goto('/settings');
    await page.getByTestId('settings-nav-developer').click();

    // The CONFIG row: the switch's immediate save lands GREEN — visible within
    // the window (the existing immediate pins assert exactly this), then it
    // DETACHES ~3s after landing with no user action (auto-waiting through
    // the fade stage + the dismiss).
    const liveSpawnIndicator = page.getByTestId('settings-save-status-live_spawn');
    await page.getByRole('switch', { name: 'Live spawn' }).click();
    await expect(liveSpawnIndicator).toHaveText('Saved');
    await expect(liveSpawnIndicator).toHaveCount(0);

    // The STAGE-PROMPT row: the debounced content save lands GREEN the same
    // way — one SaveStatus component, one lifecycle (task 10.1's both-rows
    // contract).
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');
    const briefIndicator = pane.getByTestId('stage-prompt-save-status-brief');
    await pane.getByTestId('stage-prompt-editor-brief').fill('Fade-leg brief content.');
    await expect(briefIndicator).toHaveText('Saved');
    await expect(briefIndicator).toHaveCount(0);

    // Cleanup: the project_dir baseline rides back + the scratch dir goes.
    if (projectDirBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/project_dir', {
            value: String(projectDirBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
    rmSync(projectDir, { recursive: true, force: true });
});

test("a failed field's red indicator persists past the window and survives the correction edit (row: settings)", async ({
    page,
    request,
}) => {
    // §10's EXCEPTION: RED (failure + the API's message) STAYS — no fade, no
    // timer, NO clear-on-edit — until the field's NEXT save lands. The
    // "past the window" legs wait deterministically (the red schedules NO
    // timers — a green would have detached by then; no flake).
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const heartbeatBaseline = baselineBody.settings.find((item) => item.key === 'heartbeat_timeout_seconds');
    // Idempotent clean slate (the built-in default tier).
    await apiDelete(request, '/api/settings/heartbeat_timeout_seconds').catch(() => undefined);

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    const indicator = page.getByTestId('settings-save-status-heartbeat_timeout_seconds');
    const heartbeatInput = page.getByLabel('Heartbeat timeout (seconds) value');

    // A refused save (the registry's positive-integer rule — the suite's
    // established 422 leg): the red lands with the API's message.
    await heartbeatInput.fill('abc');
    await expect(indicator).toContainText('heartbeat_timeout_seconds');

    // PAST the ~3s window: the red is STILL attached (it never fades; a green
    // would have detached by now).
    await page.waitForTimeout(3500);
    await expect(indicator).toBeAttached();
    await expect(indicator).toHaveText(/heartbeat_timeout_seconds/);

    // The CORRECTION EDIT does not clear it (the §10 reversal — the error
    // stays visible THROUGH the fix): typing the valid value, the red still
    // stands until the debounced save lands.
    await heartbeatInput.fill('90');
    await expect(indicator).toBeAttached();

    // The corrected save REPLACES it: GREEN lands (then fades ~3s — the
    // shared lifecycle).
    await expect(indicator).toHaveText('Saved');
    await expect(indicator).toHaveCount(0);

    // … and a FURTHER failure replaces the green with the NEW API message
    // (still persisting — the red's lifecycle owns no timers).
    await heartbeatInput.fill('xyz');
    await expect(indicator).toContainText('heartbeat_timeout_seconds');
    await page.waitForTimeout(3500);
    await expect(indicator).toBeAttached();

    // The baseline restored (file-tier semantics: the seeded baseline PUTs
    // back; anything else DELETEs).
    if (heartbeatBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/heartbeat_timeout_seconds', {
            value: String(heartbeatBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/heartbeat_timeout_seconds').catch(() => undefined);
    }
});

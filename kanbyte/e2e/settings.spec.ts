// Settings-page click-throughs (add-settings-page task 7.1; board-ui;
// redesign-settings-page): the board's gear affordance navigates to
// /settings — the master-detail shell (vertical section nav from the registry
// groups + one pane per section), draft-then-save editing (fields are
// editable drafts from the start; the pane footer's Cancel discards, Save
// fires ONE PUT /api/settings/{key} per changed field — the SAME parity doors
// agents use, design decision 9), the settings-local filter, and the theme
// override taking effect on the server-rendered head script (D3 — no client
// storage). Against the app AS SERVED (binary front), no mocked backend: real
// SQLite, real services.
//
// The dual-path event-shape parity (config_changed frames, actor-only
// difference) is pinned by the cargo contract pilot
// (tests/contract.rs::the_settings_pilot_...); settings events are ticketless,
// so this leg asserts the resulting STATE via the UI + GET snapshot instead.
import { expect, test } from '@playwright/test';

import { apiDelete, apiGet, apiPost } from './helpers/api';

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
    await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible();

    // The nav lists the registry's groups in registry order; the first
    // section is active on arrival (marked for assistive technology).
    await expect(page.getByTestId('settings-nav-appearance')).toBeVisible();
    await expect(page.getByTestId('settings-nav-agent-runtime')).toBeVisible();
    await expect(page.getByTestId('settings-nav-agents')).toBeVisible();
    await expect(page.getByTestId('settings-nav-developer')).toBeVisible();
    await expect(page.getByTestId('settings-nav-appearance')).toHaveAttribute('aria-current', 'true');
    // Developer is the LAST nav section (add-developer-section-deep-links D1:
    // live_spawn sits at the END of the registry, so the group renders last);
    // Appearance stays the default-on-arrival section.
    const navButtons = page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button');
    await expect(navButtons).toHaveCount(4);
    await expect(navButtons.nth(3)).toHaveAttribute('data-testid', 'settings-nav-developer');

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

    // All eleven registry items render across the panes (D8 +
    // add-agent-registry + add-developer-section-deep-links) — the runtime
    // pane carries eight, the secret last there.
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

test('the theme draft saves a db override that the server renders, and clears back (row: settings)', async ({
    page,
    request,
}) => {
    // Idempotent clean slate (the dev server may carry accumulated state).
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/settings');
    // Appearance is the default section; the theme draft starts at its
    // resolved value (unset — the select shows the disabled placeholder).
    const themeBadge = page.getByTestId('settings-row-theme').locator('span[title*="tier"]');
    await expect(themeBadge).toHaveText('default');
    const themeSelect = page.getByLabel('Theme value');
    await expect(themeSelect).toHaveValue('');

    // Draft-then-save: pick dark, press the pane's Save — ONE PUT through the
    // parity endpoint is the door (no human-only path).
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/theme'),
    );
    await themeSelect.selectOption('dark');
    await page.getByTestId('settings-save').click();
    expect((await putResponse).ok()).toBeTruthy();

    // The reload re-resolves from the server: the row's source badge flips to
    // the db tier (auto-waiting — the reload lands asynchronously).
    await expect(themeBadge).toHaveText('db');
    await expect(themeSelect).toHaveValue('dark');
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    const theme = body.settings.find((item) => item.key === 'theme');
    expect(theme?.value).toBe('dark');
    expect(theme?.source).toBe('db');

    // D3 end-to-end: the override takes effect on the SERVER-RENDERED head
    // script — the board page loads with the dark class applied pre-paint.
    await page.goto('/');
    await expect(page.locator('html')).toHaveClass(/dark/);

    // Clear the override: the value falls back (theme has no env tier → the
    // follow-OS default), and the head script stops pinning dark.
    await page.goto('/settings');
    await page.getByTestId('settings-clear-theme').click();
    await expect(themeBadge).toHaveText('default');
    await expect(page.getByLabel('Theme value')).toHaveValue('');
    await page.goto('/');
    await expect(page.locator('html')).not.toHaveClass(/dark/);
});

test('the board theme toggle writes the setting and survives a reload (row: settings)', async ({ page, request }) => {
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/');
    await expect(page.locator('html')).not.toHaveClass(/dark/);

    // The board's toggle: optimistic flip + PUT /api/settings/theme.
    await page.getByRole('button', { name: 'Switch to dark theme' }).click();
    await expect(page.locator('html')).toHaveClass(/dark/);

    // Persistence lives SERVER-SIDE (D3): a fresh load still renders dark —
    // no client storage involved.
    await page.reload();
    await expect(page.locator('html')).toHaveClass(/dark/);
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    expect(body.settings.find((item) => item.key === 'theme')?.source).toBe('db');

    await apiDelete(request, '/api/settings/theme').catch(() => undefined);
});

test('the live_spawn draft writes and clears a db override (row: settings)', async ({ page, request }) => {
    // Idempotent clean slate (the dev server may carry accumulated state).
    await apiDelete(request, '/api/settings/live_spawn').catch(() => undefined);

    // The env tier's value is whatever the server booted with (the Playwright
    // config defaults KANBYTE_LIVE_SPAWN to false — the structural spawn
    // guard). Capture it as the baseline; the override below takes the
    // OPPOSITE value, so the suite's spawn behavior never flips mid-run.
    let body = await apiGet<SettingsBody>(request, '/api/settings');
    const baseline = body.settings.find((item) => item.key === 'live_spawn')?.value === true;
    const override = baseline ? 'false' : 'true';

    await page.goto('/settings');
    await page.getByTestId('settings-nav-developer').click();
    // The row shows env as the source until an override exists.
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('env');

    // Boolean items edit through a true/false select; set the override value,
    // save through the pane footer.
    await page.getByLabel('Live spawn value').selectOption(override);
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/live_spawn'),
    );
    await page.getByTestId('settings-save').click();
    expect((await putResponse).ok()).toBeTruthy();
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('db');
    body = await apiGet<SettingsBody>(request, '/api/settings');
    let liveSpawn = body.settings.find((item) => item.key === 'live_spawn');
    expect(liveSpawn?.value).toBe(override === 'true');
    expect(liveSpawn?.source).toBe('db');

    // Clear: the value falls back to the ENV tier (the clear-falls-back
    // resolution, D1 — unlike theme, live_spawn HAS an env tier).
    await page.getByTestId('settings-clear-live_spawn').click();
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('env');
    body = await apiGet<SettingsBody>(request, '/api/settings');
    liveSpawn = body.settings.find((item) => item.key === 'live_spawn');
    expect(liveSpawn?.source).toBe('env');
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

test('a partial section save stands the successful field and keeps the failed draft (row: settings)', async ({
    page,
    request,
}) => {
    // Idempotent clean slates for both fields this test drives.
    await apiDelete(request, '/api/settings/opencode_api_url').catch(() => undefined);
    await apiDelete(request, '/api/settings/heartbeat_timeout_seconds').catch(() => undefined);

    await page.goto('/settings');
    await page.getByTestId('settings-nav-agent-runtime').click();

    // Two changed drafts in one pane: a valid new API URL and an INVALID
    // heartbeat value — non-empty (so it passes the framework's `required`
    // gate) but refused by the registry's positive-integer rule, so the 422
    // reason names the key.
    await page.getByLabel('OpenCode API URL value').fill('http://127.0.0.1:9999');
    await page.getByLabel('Heartbeat timeout (seconds) value').fill('abc');

    const refusal = page.waitForResponse(
        (response) =>
            response.request().method() === 'PUT' && response.url().includes('/api/settings/heartbeat_timeout_seconds'),
    );
    await page.getByTestId('settings-save').click();

    // The failed field's refusal toasts with the API's message (naming the
    // key), and its draft stays for correction (Inertia preserves client
    // state across the post-save reload).
    expect((await refusal).status()).toBe(422);
    await expect(page.getByTestId('action-toasts')).toContainText('heartbeat_timeout_seconds');
    await expect(page.getByLabel('Heartbeat timeout (seconds) value')).toHaveValue('abc');

    // The successful save stands: the reload shows the new effective value +
    // source; the refused field stored nothing.
    await expect(page.getByTestId('settings-row-opencode_api_url').locator('span[title*="tier"]')).toHaveText('db');
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    expect(body.settings.find((item) => item.key === 'opencode_api_url')?.value).toBe('http://127.0.0.1:9999');
    expect(body.settings.find((item) => item.key === 'opencode_api_url')?.source).toBe('db');
    expect(body.settings.find((item) => item.key === 'heartbeat_timeout_seconds')?.source).not.toBe('db');

    await apiDelete(request, '/api/settings/opencode_api_url').catch(() => undefined);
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

    // Drafts are keyboard-operable native inputs: focus, type, the value
    // moves; the pane footer's Cancel (Enter) discards it WITHOUT a write.
    const before = await apiGet<SettingsBody>(request, '/api/settings');
    const herdrBefore = before.settings.find((item) => item.key === 'herdr_bin');
    const herdrInput = page.getByLabel('herdr binary value');
    await herdrInput.focus();
    await herdrInput.press('Control+a');
    await page.keyboard.type('kbd-bin');
    await expect(herdrInput).toHaveValue('kbd-bin');
    await page.getByTestId('settings-cancel').focus();
    await page.keyboard.press('Enter');
    await expect(herdrInput).toHaveValue(String(herdrBefore?.value ?? ''));

    // No write happened: the store is untouched.
    const after = await apiGet<SettingsBody>(request, '/api/settings');
    const herdrAfter = after.settings.find((item) => item.key === 'herdr_bin');
    expect(herdrAfter?.source).not.toBe('db');
    expect(herdrAfter?.value).toEqual(herdrBefore?.value);
});

test('every enterable key saves through its pane and resolves (row: settings)', async ({ page, request }) => {
    // add-e2e-flow-suite task 7.3 — the UI door's COVERAGE counterpart to the
    // harness's Leg B API door: all ten enterable registry keys, each driven
    // draft-then-save through its pane (Appearance: theme; Agent runtime: the
    // seven; Developer: live_spawn — add-developer-section-deep-links moved
    // it out of the runtime pane; Agents: default_assigned), asserting ONE PUT
    // per changed field, the source badge flipping to db, and the value
    // resolving. The secret (opencode_password) stays listed-valueless-and-
    // locked (D5).
    //
    // The ten enterable keys + a distinctive target value each. The targets are
    // chosen clear of every env/default baseline the Playwright boot resolves
    // (live_spawn=false env, high_thinking=true default, herdr_bin=/nonexistent/…,
    // opencode_api_url=the shim, kanbyte_api_base=:8000/api, …), so every draft
    // is a genuine CHANGE (a draft equal to the resolved value would not PUT).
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
    };
    const ENTERABLE = Object.keys(TARGETS);
    const PROBE_AGENT = 'e2e-ui-probe';

    // Idempotent clean slates: clear every override this test drives, and
    // re-register the probe agent (the default_assigned choice validates
    // against the ENABLED pool — the agent must exist before the page loads so
    // the select carries it as an option).
    for (const key of ENTERABLE) {
        await apiDelete(request, `/api/settings/${key}`).catch(() => undefined);
    }
    await apiDelete(request, `/api/agents/${PROBE_AGENT}`).catch(() => undefined);
    await apiPost(request, '/api/agents', { name: PROBE_AGENT, role: 'executor', model: 'llama-local/ui-probe' });

    // The PUT counter: ONE per changed field (the pane footer's contract).
    // Registered once; reset before each pane's Save (only Save fires PUTs —
    // the post-save reload is a GET, so the count stays scoped to the Save).
    let putCount = 0;
    page.on('request', (req) => {
        if (req.method() === 'PUT' && req.url().includes('/api/settings/')) {
            putCount += 1;
        }
    });

    await page.goto('/settings');

    const badge = (key: string) => page.getByTestId(`settings-row-${key}`).locator('span[title*="tier"]');

    // -- Appearance pane: theme (a choice select). ---------------------------
    await page.getByTestId('settings-nav-appearance').click();
    await expect(page.getByTestId('settings-row-theme')).toBeVisible();
    putCount = 0;
    await page.getByLabel('Theme value').selectOption('dark');
    await page.getByTestId('settings-save').click();
    await expect(badge('theme')).toHaveText('db');
    expect(putCount).toBe(1);

    // -- Agent runtime pane: the seven enterable keys (the secret excluded). --
    await page.getByTestId('settings-nav-agent-runtime').click();

    // The boolean edits through a true/false select; the rest are text
    // inputs. Each draft moves off its resolved baseline (a genuine change).
    await page.getByLabel('High thinking value').selectOption('false');
    await page.getByLabel('OpenCode model value').fill(TARGETS.opencode_model);
    await page.getByLabel('OpenCode API URL value').fill(TARGETS.opencode_api_url);
    await page.getByLabel('herdr binary value').fill(TARGETS.herdr_bin);
    await page.getByLabel('Heartbeat timeout (seconds) value').fill(TARGETS.heartbeat_timeout_seconds);
    await page.getByLabel('Stall timeout (seconds) value').fill(TARGETS.stall_timeout_seconds);
    await page.getByLabel('KanByte API base value').fill(TARGETS.kanbyte_api_base);

    putCount = 0;
    await page.getByTestId('settings-save').click();
    // All seven badges flip to db (auto-waiting across the post-save reload).
    for (const key of [
        'opencode_model',
        'opencode_api_url',
        'herdr_bin',
        'heartbeat_timeout_seconds',
        'stall_timeout_seconds',
        'high_thinking',
        'kanbyte_api_base',
    ]) {
        await expect(badge(key)).toHaveText('db');
    }
    // ONE PUT per changed field — seven fields, seven PUTs.
    expect(putCount).toBe(7);

    // The secret (D5): listed, valueless, and NOT editable here (no draft
    // control at all) — the coverage counterpart's locked-row assertion.
    const secretRow = page.getByTestId('settings-row-opencode_password');
    await expect(secretRow.getByText('Set via environment')).toBeVisible();
    await expect(secretRow.locator('input, select, button')).toHaveCount(0);

    // -- Agents pane: default_assigned (the choice lists the enabled pool). --
    await page.getByTestId('settings-nav-agents').click();
    await expect(page.getByTestId('settings-row-agent.default_assigned')).toBeVisible();
    putCount = 0;
    await page.getByLabel('Default assigned agent value').selectOption(PROBE_AGENT);
    await page.getByTestId('settings-save').click();
    await expect(badge('agent.default_assigned')).toHaveText('db');
    expect(putCount).toBe(1);

    // -- Developer pane: live_spawn (add-developer-section-deep-links — the
    // Developer group renders LAST; the leg drives the row through ITS pane:
    // nav click → row visible → the true/false select → Save → badge db). ---
    await page.getByTestId('settings-nav-developer').click();
    await expect(page.getByTestId('settings-row-live_spawn')).toBeVisible();
    putCount = 0;
    await page.getByLabel('Live spawn value').selectOption('true');
    await page.getByTestId('settings-save').click();
    await expect(badge('live_spawn')).toHaveText('db');
    expect(putCount).toBe(1);

    // -- The resolved state: every enterable key now reads source=db with the
    // target value (one GET snapshot — the server stays the source of truth). --
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    for (const key of ENTERABLE) {
        const setting = body.settings.find((item) => item.key === key);
        expect(setting?.source, `${key} source`).toBe('db');
        // Booleans resolve to a boolean; the rest to the target string.
        if (key === 'live_spawn' || key === 'high_thinking') {
            expect(setting?.value, `${key} value`).toBe(TARGETS[key] === 'true');
        } else {
            expect(String(setting?.value), `${key} value`).toBe(TARGETS[key]);
        }
    }

    // -- Cleanup: clear every override + remove the probe agent (the registry
    // back to its baseline; the shared DB stays clean for the next run). -----
    for (const key of ENTERABLE) {
        await apiDelete(request, `/api/settings/${key}`).catch(() => undefined);
    }
    await apiDelete(request, `/api/agents/${PROBE_AGENT}`).catch(() => undefined);
});

// -- add-settings-header-controls (design D7): the header's top-right control
// group — the theme toggle + the close-x (furthest right), mirroring the
// board header's theme-then-gear order. Additive; the left side (← Board,
// heading, helper span) stays untouched. --------------------------------------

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

    // The left side is UNCHANGED: ← Board (its own label), heading, helper span.
    await expect(page.getByRole('button', { name: 'Back to the board' })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible();
    await expect(
        page.getByText('Section panes · effective value + source · drafts save through the parity API'),
    ).toBeVisible();
});

test('the close-x control returns to the board by click and keyboard (row: settings)', async ({ page }) => {
    await page.goto('/settings');

    // Click: the identical router.visit('/') behaviour as the ← Board button.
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

    // The board's contract reused (D4): optimistic flip + PUT
    // /api/settings/theme (the settings e2e pattern) — aria-pressed IS the
    // dark state, and the .dark class flips with it (applyTheme).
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

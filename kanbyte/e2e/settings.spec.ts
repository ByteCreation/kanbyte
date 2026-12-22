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

import { apiDelete, apiGet } from './helpers/api';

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
    await expect(page.getByTestId('settings-nav-appearance')).toHaveAttribute('aria-current', 'true');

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
    // add-agent-registry) — the runtime pane carries nine, the secret last.
    for (const key of [
        'live_spawn',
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
    await page.getByTestId('settings-nav-agent-runtime').click();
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

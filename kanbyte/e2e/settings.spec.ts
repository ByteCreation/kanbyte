// Settings-page click-throughs (add-settings-page task 7.1; board-ui): the
// board's gear affordance navigates to /settings, every registry item renders
// in its group with effective value + source + take-effect, inline edits write
// through the PARITY endpoints (PUT/DELETE /api/settings/{key} — the same door
// agents use, design decision 9), and the theme override takes effect on the
// server-rendered head script (D3 — no client storage). Against the app AS
// SERVED (binary front), no mocked backend: real SQLite, real services.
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

test('the gear affordance opens the settings page with every item grouped (row: settings)', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('open-settings').click();
    await expect(page).toHaveURL(/\/settings$/);
    await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible();

    // All eleven registry items render (D8 + add-agent-registry), in their
    // groups.
    await expect(page.getByTestId('settings-row-theme')).toBeVisible();
    for (const key of [
        'live_spawn',
        'opencode_model',
        'opencode_api_url',
        'herdr_bin',
        'heartbeat_timeout_seconds',
        'stall_timeout_seconds',
        'high_thinking',
        'kanbyte_api_base',
        'agent.default_assigned',
    ]) {
        await expect(page.getByTestId(`settings-row-${key}`)).toBeVisible();
    }
    await expect(page.getByTestId('settings-row-opencode_password')).toBeVisible();
    const headings = await page.locator('main h2').allTextContents();
    expect(headings).toEqual(['Appearance', 'Agent runtime', 'Agents']);

    // The secret item (D5): listed, valueless, NOT editable here.
    const secretRow = page.getByTestId('settings-row-opencode_password');
    await expect(secretRow.getByText('Set via environment')).toBeVisible();
    await expect(secretRow.getByTestId('settings-edit-opencode_password')).toHaveCount(0);
});

test('the theme edit writes a db override that the server renders, and clears back (row: settings)', async ({
    page,
    request,
}) => {
    // Idempotent clean slate (the dev server may carry accumulated state).
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/settings');
    await expect(page.getByTestId('settings-row-theme').locator('span[title*="tier"]')).toHaveText('default');

    // Inline edit: open the editor, pick dark, save — the parity endpoint is
    // the door (no human-only path).
    await page.getByTestId('settings-edit-theme').click();
    await page.getByLabel('Theme value').selectOption('dark');
    await page.getByTestId('settings-save-theme').click();

    // The reload re-resolves from the server: the row's source badge flips to
    // the db tier (auto-waiting — the reload lands asynchronously).
    const themeBadge = page.getByTestId('settings-row-theme').locator('span[title*="tier"]');
    await expect(themeBadge).toHaveText('db');
    await expect(page.getByTestId('settings-row-theme').locator('code').nth(1)).toHaveText('dark');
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
    await page.getByTestId('settings-edit-theme').click();
    await page.getByTestId('settings-clear-theme').click();
    await expect(themeBadge).toHaveText('default');
    await expect(page.getByTestId('settings-row-theme').locator('code').nth(1)).toHaveText('unset');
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

test('the live_spawn edit writes and clears a db override (row: settings)', async ({ page, request }) => {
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
    // The row shows env as the source until an override exists.
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('env');

    // Boolean items edit through a true/false select; set the override value,
    // save.
    await page.getByTestId('settings-edit-live_spawn').click();
    await page.getByLabel('Live spawn value').selectOption(override);
    await page.getByTestId('settings-save-live_spawn').click();
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('db');
    body = await apiGet<SettingsBody>(request, '/api/settings');
    let liveSpawn = body.settings.find((item) => item.key === 'live_spawn');
    expect(liveSpawn?.value).toBe(override === 'true');
    expect(liveSpawn?.source).toBe('db');

    // Clear: the value falls back to the ENV tier (the clear-falls-back
    // resolution, D1 — unlike theme, live_spawn HAS an env tier).
    await page.getByTestId('settings-edit-live_spawn').click();
    await page.getByTestId('settings-clear-live_spawn').click();
    await expect(page.getByTestId('settings-row-live_spawn').locator('span[title*="tier"]')).toHaveText('env');
    body = await apiGet<SettingsBody>(request, '/api/settings');
    liveSpawn = body.settings.find((item) => item.key === 'live_spawn');
    expect(liveSpawn?.source).toBe('env');
    expect(liveSpawn?.value).toBe(baseline);
});

test('the settings controls are keyboard-operable (row: settings)', async ({ page, request }) => {
    await apiDelete(request, '/api/settings/theme').catch(() => undefined);

    await page.goto('/settings');
    // Focus the theme row's Edit button and activate it with the keyboard —
    // the editor opens, and Cancel restores the row without a write.
    await page.getByTestId('settings-edit-theme').focus();
    await page.keyboard.press('Enter');
    await expect(page.getByLabel('Theme value')).toBeVisible();
    await page.getByRole('button', { name: 'Cancel' }).focus();
    await page.keyboard.press('Enter');
    await expect(page.getByLabel('Theme value')).toHaveCount(0);

    // No write happened: the store is untouched.
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    expect(body.settings.find((item) => item.key === 'theme')?.source).toBe('default');
});

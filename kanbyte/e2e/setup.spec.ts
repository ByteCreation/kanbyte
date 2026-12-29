// First-start onboarding click-throughs (add-file-driven-config D6): the
// wizard at /setup — the redirect while kanbyte.env is MISSING, the min-set
// flow (project dir + endpoint → discovery → review → complete), the board
// staying usable after, and the file landing with the written entries. The
// flush endpoint is the documented re-read path for a hand-edited (here:
// deleted) file — the cache is read-once, no watcher — so this spec deletes
// the scratch kanbyte.env, flushes, and walks the fresh-start path. The
// baseline (the migration-seeded file entries — the first request seeds them
// from the boot's env keys) is captured up front and restored in the cleanup
// (the suite shares one server: every later run boots fresh).
//
// Against the app AS SERVED (binary front), no mocked backend: real SQLite,
// real services, real endpoints. The discovery leg rides the hermetic shim
// (no /api/model route → the graceful ladder: empty listing + warning +
// manual entry — never a dead end).
import { rmSync, readFileSync } from 'node:fs';

import { expect, test } from '@playwright/test';

import { apiGet, apiPost, apiPut, apiDelete } from './helpers/api';

interface SettingResource {
    key: string;
    value: string | number | boolean | null;
    source: string;
}

interface SettingsBody {
    settings: SettingResource[];
}

interface FlushBody {
    reloaded: boolean;
    warnings: string[];
}

/** The scratch kanbyte.env (playwright.config.ts exports it; the webserver
 *  deletes + reseeds it on every boot). */
function confPath(): string {
    return process.env['E2E_KANBYTE_ENV'] ?? 'storage/app/e2e-kanbyte.env';
}

/** The hermetic OpenCode shim's URL (the wizard's entered endpoint). */
function shimUrl(): string {
    return `http://127.0.0.1:${process.env['E2E_SHIM_PORT'] ?? 8897}`;
}

test('the first-start wizard collects the min set and the board stays usable (row: setup)', async ({
    page,
    request,
}) => {
    // 1. The baseline (the file exists by now — the first request seeded it
    //    from the boot's env keys; earlier specs rode the board). Capture it:
    //    the cleanup restores the file-tier entries.
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');
    const fileTierKeys = baselineBody.settings.filter((setting) => setting.source === 'file');

    // 2. Delete the scratch kanbyte.env + FLUSH (the documented re-read path —
    //    the cache is read-once; the flush re-reads the disk and finds the
    //    file MISSING: `reloaded: false` + a warning, never a hard failure).
    rmSync(confPath(), { force: true });
    const flush = await apiPost<FlushBody>(request, '/api/settings/flush-cache', {});
    expect(flush.reloaded).toBe(false);

    // 3. The redirect: a web request while the file is MISSING lands on /setup
    //    (the soft gate; the claim is consumed — the migration does NOT reseed,
    //    the wizard owns the file from here).
    await page.goto('/');
    await expect(page).toHaveURL(/\/setup$/);
    await expect(page.getByRole('heading', { name: 'Welcome to Kanbyte' })).toBeVisible();

    // 4. Step 1 — the connection panel: the min set's first two fields.
    await expect(page.getByTestId('setup-panel-connection')).toBeVisible();
    await page.getByTestId('setup-project-dir').fill('/srv/kanbyte-e2e-wizard');
    await page.getByTestId('setup-api-url').fill(shimUrl());
    await page.getByTestId('setup-continue').click();

    // 5. Step 2 — the model panel: discovery rides GET /api/models with the
    //    ENTERED values; the shim has no /api/model route → the graceful
    //    ladder (empty listing + the warning + manual entry stands). The model
    //    stays UNSET here (the server default applies at spawn — never a dead
    //    end).
    await expect(page.getByTestId('setup-panel-model')).toBeVisible();
    await expect(page.getByTestId('setup-model-warning')).toBeVisible();
    await page.getByTestId('setup-continue').click();

    // 6. Step 3 — the review: the min set + the live_spawn-stays-off note.
    //    (The env-secret warning block — D5: warned about, never collected —
    //    renders ONLY while a secret is unset; this boot carries BOTH (the
    //    webserver's dummy OPENCODE_PASSWORD export + the .env seed token),
    //    so the block is absent here — the warning path rides the setup_page
    //    Rust tests + the D6 copy, not this env-state-dependent assertion.)
    await expect(page.getByTestId('setup-panel-review')).toBeVisible();
    await expect(page.getByTestId('setup-review-min-set')).toContainText('/srv/kanbyte-e2e-wizard');
    await expect(page.getByTestId('setup-review-min-set')).toContainText(shimUrl());
    await expect(page.getByTestId('setup-review-min-set')).toContainText('unset — the server default applies');
    await expect(page.getByTestId('setup-live-spawn-note')).toContainText('Live spawn stays OFF');

    // 7. Complete: ONE PUT per min-set field through the parity endpoints,
    //    then the board (router.visit('/')).
    await page.getByTestId('setup-complete').click();
    await expect(page).toHaveURL(/\/$/);
    // The board is usable (the six stage columns — never hard-gated).
    await expect(page.locator('main > section')).toHaveCount(6);

    // 8. The file landed with the written entries (project_dir + the entered
    //    endpoint; the model stays unset — no entry).
    const written = readFileSync(confPath(), 'utf8');
    expect(written).toContain('project_dir = /srv/kanbyte-e2e-wizard');
    expect(written).toContain(`opencode_api_url = ${shimUrl()}`);
    expect(written).not.toContain('opencode_model');

    // 9. Cleanup: restore the seeded baselines (the file-tier entries PUT back
    //    through the parity endpoints — LENIENT: a stale baseline value (an
    //    earlier spec's default_assigned pointing at a deleted agent) may not
    //    re-validate; a refused restore leaves the key at its default) + clear
    //    the wizard's additions the baseline did not carry.
    for (const setting of fileTierKeys) {
        await apiPut(request, `/api/settings/${setting.key}`, { value: String(setting.value) }).catch(() => undefined);
    }
    for (const key of ['project_dir', 'opencode_model']) {
        const base = baselineBody.settings.find((setting) => setting.key === key);
        if (base?.source !== 'file') {
            await apiDelete(request, `/api/settings/${key}`).catch(() => undefined);
        }
    }
});

test('the skip acknowledgment writes the file and stops the redirect (row: setup)', async ({ page, request }) => {
    // The skip path (D6 — skippable; the board is NEVER hard-gated): delete
    // the file + flush again, land on /setup, SKIP — the empty file lands
    // (acknowledged) and the board renders.
    const baselineBody = await apiGet<SettingsBody>(request, '/api/settings');

    rmSync(confPath(), { force: true });
    await apiPost<FlushBody>(request, '/api/settings/flush-cache', {});
    await page.goto('/');
    await expect(page).toHaveURL(/\/setup$/);

    await page.getByTestId('setup-skip').click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.locator('main > section')).toHaveCount(6);
    expect(readFileSync(confPath(), 'utf8').length).toBeGreaterThan(0);

    // The redirect stopped (the file exists again — the gate never re-fires).
    await page.goto('/');
    await expect(page).toHaveURL(/\/$/);

    // Cleanup: restore the seeded baselines (skip left an EMPTY file — the
    // baseline entries ride back through the parity endpoints; LENIENT: a
    // stale baseline value may not re-validate — a refused restore leaves the
    // key at its default).
    for (const setting of baselineBody.settings) {
        if (setting.source === 'file') {
            await apiPut(request, `/api/settings/${setting.key}`, { value: String(setting.value) }).catch(
                () => undefined,
            );
        }
    }
});

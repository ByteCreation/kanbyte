// Config-dependency enforcement (enforce-config-dependencies-and-first-start-
// guidance §4): the six ADDITIVE legs — the prompts-door actionable refusal,
// the guidance dialog (direct save + persistent dismissal + free browsing),
// the wizard copy, the prerequisite-set lift, the ticket-creation gate, and
// the amber header indicator — PLUS the three Batch E legs (dark-mode dialog
// title + "!"-reopen there, essential-first nav pin, amber essential note)
// PLUS the three Batch F legs (the picker's graceful failure on both inputs +
// the Project-pane info section; the picker's SUCCESS path rides the cargo
// hermetic tests — Playwright cannot drive a real OS dialog) PLUS the two
// Batch G legs (the New Brief dialog's PRE-EMPTIVE gate while a
// ticket-creation prerequisite is unset + the lift once it's set — the
// error-on-attempt backstop above SURVIVES unchanged, decision 28).
// Spawn-off throughout (KANBYTE_LIVE_SPAWN=false
// at boot; no agents, no herdr — the dialog + indicator are UI-only and the
// fail-soft spawn is never exercised).
//
// State discipline (the suite shares one server; settings.spec's pattern):
// every leg that needs the UNSET state captures the boot baseline (the first
// request's first-start migration seeds project_dir from KANBYTE_PROJECT_DIR —
// webserver.sh exports it) in beforeEach and restores it in afterEach — so a
// mid-test failure never leaks the unset state into the next spec. The e2e
// instance is a WORKING instance from the first request on (project_dir set):
// the guidance dialog + amber indicator stay quiet on the other specs' board
// loads, and the ticket fixtures pass the creation gate.
//
// The 4.4 leg WRITES a project prompt file on its success half (the prompts
// door's file tier) — the cleanup rides the brief prompt back to its pre-leg
// state (settings.spec's "all badges default" pin runs AFTER this spec
// alphabetically and would otherwise see a stale `project` badge).
import { rmSync } from 'node:fs';

import { expect, test, type APIRequestContext } from '@playwright/test';

import { apiGet, apiPut, apiDelete } from './helpers/api';
import { uniqueTitle } from './helpers/fixtures';

interface SettingResource {
    key: string;
    value: string | null;
    source: string;
}

interface SettingsBody {
    settings: SettingResource[];
}

interface PromptResource {
    stage: string;
    content: string;
    source: string;
    model: string | null;
}

/** The boot baseline (the file-tier entry webserver.sh pre-wrote). */
async function getProjectDirBaseline(request: APIRequestContext): Promise<SettingResource | undefined> {
    const body = await apiGet<SettingsBody>(request, '/api/settings');
    return body.settings.find((item) => item.key === 'project_dir');
}

/** The baseline rides back (settings.spec's restore pattern: the file tier →
 *  PUT the value; otherwise DELETE — the entry leaves the file). */
async function restoreProjectDir(request: APIRequestContext, baseline: SettingResource | undefined): Promise<void> {
    if (baseline?.source === 'file' && baseline.value !== null) {
        await apiPut(request, '/api/settings/project_dir', { value: String(baseline.value) }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/project_dir').catch(() => undefined);
    }
}

let baseline: SettingResource | undefined;

test.beforeEach(async ({ request }) => {
    baseline = await getProjectDirBaseline(request);
    expect(baseline?.value, 'the e2e instance boots with project_dir set').toBeTruthy();
});

test.afterEach(async ({ request }) => {
    await restoreProjectDir(request, baseline);
});

test('the prompts-door refusal carries the actionable message + the settings link (config-dependencies 4.1)', async ({
    page,
    request,
}) => {
    // The GENUINE refusal (no mocked backend — the suite's failure pattern):
    // project_dir UNSET → the prompts pane still renders, but the stage-prompt
    // save door refuses (the prompts live in the project's files).
    await apiDelete(request, '/api/settings/project_dir');

    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');

    // The debounced content edit fires ONE PUT /api/prompts/brief → 422 + the
    // structured prerequisite → the red per-field indicator carries the
    // actionable message (naming the KEY — the settings.spec:1166 pin's shape)
    // + the REAL link to the section where the prerequisite is set.
    await pane.getByTestId('stage-prompt-editor-brief').fill('Config-dependencies refusal leg — never lands.');
    const status = pane.getByTestId('stage-prompt-save-status-brief');
    await expect(status).toContainText('project_dir', { timeout: 10_000 });
    const link = status.getByRole('link', { name: 'Set Project directory' });
    await expect(link).toBeVisible();
    // Batch F: project_dir lives in its OWN "Project" group — the refusal's
    // section slug follows the registry (the link's destination is the Project
    // section now, not Agent runtime).
    await expect(link).toHaveAttribute('href', '/settings?section=project');

    // The link navigates (a REAL anchor — full navigation; the section param
    // applies on the settings page's mount).
    await link.click();
    await expect(page).toHaveURL(/section=project/);
    await expect(page.getByTestId('settings-pane-project')).toBeVisible();
    // The failed PUT wrote nothing (the refusal lands BEFORE the write).
});

test('the guidance dialog saves project_dir directly (config-dependencies 4.2)', async ({ page, request }) => {
    const baselineValue = String(baseline?.value);

    // UNSET → the board load shows the quick-essential-setup dialog (the
    // partial-config shape the /setup redirect misses).
    await apiDelete(request, '/api/settings/project_dir');
    await page.goto('/');
    const dialog = page.getByTestId('essential-setup-dialog');
    await expect(dialog).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Set your project directory' })).toBeVisible();

    // The direct input: ONE PUT /api/settings/project_dir fires; the value
    // lands; the dialog closes through the save (the guidance satisfied —
    // never through the dismissal flag).
    await page.getByTestId('essential-setup-project-dir').fill(baselineValue);
    await page.getByTestId('essential-setup-save').click();
    await expect(dialog).toHaveCount(0, { timeout: 10_000 });

    const after = await getProjectDirBaseline(request);
    expect(after?.value).toBe(baselineValue);
});

test('the guidance dialog dismisses persistently; browsing stays free (config-dependencies 4.2)', async ({
    page,
    request,
}) => {
    await apiDelete(request, '/api/settings/project_dir');
    await page.goto('/');
    await expect(page.getByTestId('essential-setup-dialog')).toBeVisible();

    // Manual close — persists (never re-nags); NO call, NO event.
    await page.getByTestId('essential-setup-later').click();
    await expect(page.getByTestId('essential-setup-dialog')).toHaveCount(0);

    // Browsing free — the board is fully viewable (the dialog NEVER forces a
    // route); the amber indicator SURVIVES dismissal (the persistent
    // sign-post — guidance, not a gate).
    await expect(page.locator('section[aria-label="Brief column"]')).toBeVisible();
    await expect(page.getByTestId('essential-config-indicator')).toBeVisible();

    // A FRESH board mount (not a reload — the flag must ride localStorage,
    // not in-memory state): the dialog stays dismissed, the indicator stays.
    await page.goto('/');
    await expect(page.getByTestId('essential-setup-dialog')).toHaveCount(0);
    await expect(page.getByTestId('essential-config-indicator')).toBeVisible();
});

test('the wizard carries the dependent-actions copy (config-dependencies 4.3)', async ({ page }) => {
    // GET /setup renders the wizard unconditionally (the first-start REDIRECT
    // is what the missing file drives) — the copy leg needs no file surgery.
    await page.goto('/setup');

    // The reconciled reading: the project directory must be set before
    // DEPENDENT ACTIONS can be used — the board stays fully viewable either
    // way (the min-set flow + the skip acknowledgment unchanged).
    await expect(page.getByText('must be set before dependent actions')).toBeVisible();
    await expect(page.getByTestId('setup-skip')).toBeVisible();
});

test('the prerequisite-set lift unblocks the prompts save (config-dependencies 4.4)', async ({ page, request }) => {
    // The brief prompt's pre-leg state (the suite tolerates accumulated state
    // — this leg WRITES the project file on the success half; the cleanup
    // rides it back).
    const original = (await apiGet<{ prompt: PromptResource }>(request, '/api/prompts/brief')).prompt;

    await apiDelete(request, '/api/settings/project_dir');
    await page.goto('/settings');
    await page.getByTestId('settings-nav-prompts').click();
    const pane = page.getByTestId('settings-pane-stage-prompts');
    const status = pane.getByTestId('stage-prompt-save-status-brief');

    // Refused while the prerequisite is unset...
    await pane.getByTestId('stage-prompt-editor-brief').fill('Blocked by the missing prerequisite.');
    await expect(status).toContainText('project_dir', { timeout: 10_000 });

    // ...the prerequisite SET → the SAME save door proceeds (no refusal).
    await apiPut(request, '/api/settings/project_dir', { value: String(baseline?.value) });
    await pane.getByTestId('stage-prompt-editor-brief').fill('Unblocked by the set prerequisite.');
    await expect(status).toHaveText('Saved', { timeout: 10_000 });

    // Cleanup: the brief prompt file rides back to its pre-leg state (the
    // file tier — a 'default' original means NO project file; rm restores it).
    if (original.source === 'default') {
        rmSync(`${baseline?.value}/kanbyte/prompts/brief.md`, { force: true });
    } else {
        await apiPut(request, '/api/prompts/brief', { content: original.content }).catch(() => undefined);
    }
});

test('the ticket-creation gate blocks then proceeds with sign-posting (config-dependencies 4.5)', async ({
    page,
    request,
}) => {
    const title = uniqueTitle('config-gate');
    const description = 'The ticket-creation gate leg (spawn-off — the fail-soft spawn is not exercised).';

    // Board load WITH project_dir set (the guidance dialog stays quiet — no
    // overlay over the New Brief affordance).
    await page.goto('/');

    // Clear the prerequisite → the creation door refuses (the gate slots
    // BEFORE create_brief — nothing is written on refusal).
    await apiDelete(request, '/api/settings/project_dir');

    await page.getByRole('button', { name: 'New Brief', exact: true }).click();
    await page.getByPlaceholder('Title').fill(title);
    await page.getByPlaceholder('Description').fill(description);
    await page.getByRole('button', { name: 'Create Brief', exact: true }).click();

    // Error-on-attempt — the BACKSTOP (Batch G: the pre-emptive gate above is
    // the owner's primary shape, decision 27; this path stays unchanged per
    // decision 28 — the backend 422 + the inline refusal cover the stale-state
    // wrinkle, decision 30). The dialog stays open with the typed text; the
    // INLINE structured refusal carries the actionable message + the real link.
    const refusal = page.getByTestId('new-brief-config-refusal');
    await expect(refusal).toContainText('you must set the project directory before tickets can be created', {
        timeout: 10_000,
    });
    await expect(page.getByTestId('new-brief-config-refusal-link')).toHaveAttribute(
        'href',
        '/settings?section=project',
    );

    // The backend refuses outright (the parity door — no UI bypass), with the
    // structured prerequisite body; no ticket was created.
    const refusalResponse = await request.post('/api/tickets', {
        headers: { 'Content-Type': 'application/json' },
        data: JSON.stringify({ title: `${title} — api leg`, description }),
    });
    expect(refusalResponse.status()).toBe(422);
    const refusalBody = (await refusalResponse.json()) as Record<string, unknown>;
    expect((refusalBody['prerequisite'] as Record<string, unknown> | undefined)?.['key']).toBe('project_dir');
    const ticketsBefore = await apiGet<{ tickets: { title: string }[] }>(request, '/api/tickets');
    expect(ticketsBefore.tickets.some((ticket) => ticket.title === title)).toBe(false);

    // Set the prerequisite → the SAME open form proceeds (the typed text
    // intact — the refusal never cleared it).
    await apiPut(request, '/api/settings/project_dir', { value: String(baseline?.value) });
    await page.getByRole('button', { name: 'Create Brief', exact: true }).click();
    await expect(page.getByPlaceholder('Title')).toHaveCount(0, { timeout: 10_000 });
    const ticketsAfter = await apiGet<{ tickets: { title: string }[] }>(request, '/api/tickets');
    expect(ticketsAfter.tickets.some((ticket) => ticket.title === title)).toBe(true);
});

// --- Batch G (New Brief pre-gating, tasks 8.2/8.3) — additive legs. The
// owner's 2026-12-30 ruling (design.md decisions 27-30): the dialog gates
// PRE-EMPTIVELY while a ticket-creation prerequisite is unset (the trigger
// stays clickable — the click reveals the error); the error-on-attempt backstop
// above SURVIVES unchanged (decision 28 — the backend 422 + the inline refusal
// are the enforcement; the pre-gating is UX, not security). LIVE_SPAWN caution:
// no agent launches — the "lifts" leg fills the form but NEVER submits. ----

test('the New Brief dialog gates pre-emptively while the prerequisite is unset (Batch G 8.2/8.3)', async ({
    page,
    request,
}) => {
    // The blank-slate state — the leg manages its OWN state (the
    // beforeEach/afterEach baseline ride restores it; the dev instance is
    // NOT assumed blank).
    await apiDelete(request, '/api/settings/project_dir');
    await page.goto('/');

    // The guidance overlay pops on the blank-slate load — dismiss it (the
    // established pattern) so the board's own affordances are reachable.
    await page.getByTestId('essential-setup-later').click();

    // The TRIGGER stays clickable (the click is how the error is revealed —
    // decision 27): the dialog OPENS with the explicit error.
    await page.getByRole('button', { name: 'New Brief', exact: true }).click();

    // The error names the prerequisite + the real link to the Project section.
    const error = page.getByTestId('new-brief-prereq-error');
    await expect(error).toBeVisible();
    await expect(error).toContainText('you must set the project directory before tickets can be created');
    const link = page.getByTestId('new-brief-prereq-error-link');
    await expect(link).toHaveAttribute('href', '/settings?section=project');

    // The form is greyed out (disabled inputs) + Create Brief disabled.
    await expect(page.getByPlaceholder('Title')).toBeDisabled();
    await expect(page.getByPlaceholder('Description')).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Create Brief', exact: true })).toBeDisabled();

    // The link NAVIGATES to the Project section (the sign-post is real).
    await link.click();
    await expect(page).toHaveURL(/section=project/);
    await expect(page.getByTestId('settings-pane-project')).toBeVisible();
});

test('setting the prerequisite lifts the New Brief gate — the dialog is fully usable (Batch G 8.2/8.3)', async ({
    page,
}) => {
    // The prerequisite is SET (the boot baseline — the file's state discipline
    // guarantees it): no pre-emptive error; the form is live.
    await page.goto('/');
    await page.getByRole('button', { name: 'New Brief', exact: true }).click();

    await expect(page.getByTestId('new-brief-prereq-error')).toHaveCount(0);
    await expect(page.getByPlaceholder('Title')).toBeEnabled();
    await expect(page.getByPlaceholder('Description')).toBeEnabled();

    // Create Brief per the form rules: disabled while empty…
    const create = page.getByRole('button', { name: 'Create Brief', exact: true });
    await expect(create).toBeDisabled();
    // …enabled once BOTH fields are filled (the form's own rule) — NO submit
    // (live_spawn seeded true; the leg never launches agents/runs; the fills
    // are client-side only — no PUT, no event).
    await page.getByPlaceholder('Title').fill('gate-probe');
    await page.getByPlaceholder('Description').fill('gate-probe description');
    await expect(create).toBeEnabled();
    await page.getByPlaceholder('Title').fill('');
    await page.getByPlaceholder('Description').fill('');
    await expect(create).toBeDisabled();
});

test('the amber indicator sign-posts the config and clears with the prerequisite (config-dependencies 4.6 + Batch E 6.2)', async ({
    page,
    request,
}) => {
    await apiDelete(request, '/api/settings/project_dir');
    await page.goto('/');

    // The guidance dialog shows first (the overlay) — dismiss it; the amber
    // "!" indicator SURVIVES dismissal (the persistent sign-post).
    await page.getByTestId('essential-setup-later').click();
    const indicator = page.getByTestId('essential-config-indicator');
    await expect(indicator).toBeVisible();
    await expect(indicator).toHaveAttribute('aria-label', /Essential config incomplete/);

    // Batch E 6.2: clicking the "!" REOPENS the dialog — the inverse intent of
    // dismissal ("show me now" vs "not now"). The reopen clears the STORED
    // dismissal flag PERMANENTLY (one source of truth): a reload re-shows the
    // dialog even without dismissing again — and the click stays on the board
    // (no navigation to the settings deep link anymore).
    await indicator.click();
    await expect(page.getByTestId('essential-setup-dialog')).toBeVisible();
    await expect(page).not.toHaveURL(/\/settings/);
    await page.reload();
    await expect(page.getByTestId('essential-setup-dialog')).toBeVisible();

    // Dismissing AGAIN re-persists the dismissal (the no-re-nag doctrine
    // holds): a fresh load no longer re-shows it; the indicator survives.
    await page.getByTestId('essential-setup-later').click();
    await page.reload();
    await expect(page.getByTestId('essential-setup-dialog')).toHaveCount(0);
    await expect(indicator).toBeVisible();

    // Set the prerequisite → a fresh board load shows no indicator (the
    // condition follows the essential-config set — data-driven).
    await apiPut(request, '/api/settings/project_dir', { value: String(baseline?.value) });
    await page.goto('/');
    await expect(page.getByTestId('essential-config-indicator')).toHaveCount(0);
});

// --- Batch E (dark-mode test refinements, tasks 6.7) — additive legs -------

test('the guidance dialog title is legible in dark mode and the "!" reopens it there (Batch E 6.1/6.7)', async ({
    page,
    request,
}) => {
    await apiDelete(request, '/api/settings/project_dir');
    // Dark mode rides the SERVER-SIDE theme setting (app.html's blocking
    // inline script applies it before first paint — FOUC-safe; the dialog
    // renders inside the board page, so it loads dark).
    await apiPut(request, '/api/settings/theme', { value: 'dark' });
    try {
        await page.goto('/');
        const heading = page.getByTestId('essential-setup-dialog').getByRole('heading', { level: 2 });
        await expect(heading).toBeVisible();
        // The title carries an explicit dark-mode color — zinc-200, which
        // Tailwind v4's palette serializes as oklch(0.92 0.004 286.32):
        // legible light text on the dark card. WITHOUT it the title falls to
        // browser-default BLACK on dark:bg-zinc-900 (the owner's report: "the
        // title can't be read on dark mode").
        await expect(heading).toHaveCSS('color', 'oklch(0.92 0.004 286.32)');

        // The "!" reopen works in dark mode too (the same signal mechanism).
        await page.getByTestId('essential-setup-later').click();
        await page.getByTestId('essential-config-indicator').click();
        await expect(page.getByTestId('essential-setup-dialog')).toBeVisible();
        await expect(page.getByTestId('essential-setup-dialog').getByRole('heading', { level: 2 })).toHaveCSS(
            'color',
            'oklch(0.92 0.004 286.32)',
        );
    } finally {
        // The theme choice is a global setting — restore "unset (follow the
        // OS)" so later specs never inherit dark (design-system.spec's
        // cleanup pattern).
        await apiDelete(request, '/api/settings/theme').catch(() => undefined);
    }
});

test('the essential-carrying group pins to the TOP of the Settings nav — the default arrival stays Appearance (Batch E 6.3 + Batch F 7.1)', async ({
    page,
}) => {
    await page.goto('/settings');

    // The pin is STRUCTURAL (regardless of the essential set's state) and
    // data-driven off the serialized `essential` field: Batch F lifted
    // project_dir into its OWN "Project" group — the essential-carrying group
    // that leads the nav now. Registry order is preserved among the rest;
    // Prompts stays immediately before Developer (the invariant).
    const navButtons = page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button');
    await expect(navButtons).toHaveCount(6);
    await expect(navButtons.nth(0)).toHaveAttribute('data-testid', 'settings-nav-project');
    await expect(navButtons.nth(1)).toHaveAttribute('data-testid', 'settings-nav-appearance');
    await expect(navButtons.nth(2)).toHaveAttribute('data-testid', 'settings-nav-agent-runtime');
    await expect(navButtons.nth(3)).toHaveAttribute('data-testid', 'settings-nav-agents');
    await expect(navButtons.nth(4)).toHaveAttribute('data-testid', 'settings-nav-prompts');
    await expect(navButtons.nth(5)).toHaveAttribute('data-testid', 'settings-nav-developer');

    // The pin is a NAV-order change, NOT an arrival change: Appearance stays
    // the default-on-arrival section (settings.spec's invariant).
    await expect(page.getByTestId('settings-pane-appearance')).toBeVisible();
});

test('an unset essential setting carries the amber "has to be filled in" note, which clears once set (Batch E 6.4/6.7)', async ({
    page,
    request,
}) => {
    await apiDelete(request, '/api/settings/project_dir');
    // Dark mode: the note's warning-text token FLIPS (dark amber-400 =
    // rgb(251, 191, 36); the light token amber-700 = rgb(180, 83, 9)) — the
    // computed color proves the dark-mode correctness.
    await apiPut(request, '/api/settings/theme', { value: 'dark' });
    try {
        // Batch F: the project_dir row lives in the PROJECT pane now.
        await page.goto('/settings?section=project');
        const note = page.getByTestId('settings-essential-note-project_dir');
        await expect(note).toBeVisible();
        await expect(note).toHaveText('Essential — has to be filled in');
        await expect(note).toHaveCSS('color', 'rgb(251, 191, 36)');

        // Set the prerequisite → the note clears (a fresh mount resolves the
        // row as set — data-driven).
        await apiPut(request, '/api/settings/project_dir', { value: String(baseline?.value) });
        await page.reload();
        await expect(page.getByTestId('settings-essential-note-project_dir')).toHaveCount(0);
    } finally {
        await apiDelete(request, '/api/settings/theme').catch(() => undefined);
    }
});

// --- Batch F (the Project group + directory picker + info section, tasks
// 7.5/7.7) — additive legs. The picker's SUCCESS path (the real OS dialog) is
// pinned by the cargo hermetic fake-binary tests (src/infra/picker.rs) —
// Playwright cannot drive a real OS dialog (honest scope); the e2e server runs
// with a SANITIZED PATH (webserver.sh — NOTE 2: every ladder rung missing), so
// the legs below assert the GRACEFUL FAILURE path + the icon presence. ------

test('the guidance dialog input carries the picker, which degrades gracefully when unavailable (Batch F 7.4/7.7)', async ({
    page,
    request,
}) => {
    await apiDelete(request, '/api/settings/project_dir');
    await page.goto('/');

    const dialog = page.getByTestId('essential-setup-dialog');
    await expect(dialog).toBeVisible();
    // The folder-icon button rides the dialog's project_dir input (BOTH
    // inputs carry the affordance — the universal scope).
    const picker = dialog.getByTestId('directory-picker-button');
    await expect(picker).toBeVisible();
    await expect(picker).toHaveAttribute('aria-label', 'Select project directory…');

    // The click → the pending state → the GRACEFUL outcome (the e2e server's
    // sanitized PATH: every ladder rung missing): a gentle message + the
    // input UNCHANGED (the manual input stays fully available — the picker is
    // a convenience, never the only door). No crash, no navigation.
    await picker.click();
    const message = dialog.getByTestId('essential-setup-picker-message');
    await expect(message).toBeVisible({ timeout: 10_000 });
    await expect(message).toContainText('manually');
    await expect(page.getByTestId('essential-setup-project-dir')).toHaveValue('');
});

test('the Project section row carries the picker, which degrades gracefully when unavailable (Batch F 7.4/7.7)', async ({
    page,
}) => {
    await page.goto('/settings?section=project');

    const pane = page.getByTestId('settings-pane-project');
    await expect(pane).toBeVisible();
    const row = pane.getByTestId('settings-row-project_dir');
    await expect(row).toBeVisible();
    // The picker rides the project_dir row (the model-picker precedent —
    // adjacent in the row's control cluster).
    const picker = row.getByTestId('directory-picker-button');
    await expect(picker).toBeVisible();
    await expect(picker).toHaveAttribute('aria-label', 'Select project directory…');

    // The click → the GRACEFUL outcome (sanitized PATH): the message + the
    // input value UNCHANGED (whatever the resolved value is — the picker
    // neither populates nor clears on failure).
    const input = row.getByRole('textbox');
    const before = await input.inputValue();
    await picker.click();
    const message = pane.getByTestId('settings-project-picker-message');
    await expect(message).toBeVisible({ timeout: 10_000 });
    await expect(message).toContainText('manually');
    await expect(input).toHaveValue(before);
});

test('the Project pane carries the short-and-sweet info section with the pinned facts (Batch F 7.5/7.7)', async ({
    page,
}) => {
    await page.goto('/settings?section=project');

    const info = page.getByTestId('settings-project-info');
    await expect(info).toBeVisible();
    // The three PINNED facts (the lane's wording within them): the docroot /
    // the settings file tier / the prompt-file path. Guidance copy — no gate.
    await expect(info).toContainText('the docroot');
    await expect(info).toContainText('prompts, workspaces, and the production files live under it');
    await expect(info).toContainText('the settings file tier');
    await expect(info).toContainText('<project_dir>/kanbyte/prompts/<stage>.md');
});

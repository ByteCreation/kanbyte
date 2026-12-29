// Agent registry + assignment click-throughs (add-agent-registry task 7.2;
// checklist rows 31, 32, 33): the board's Assign control → the parity
// endpoint → the control reflects the assignment → History shows the
// `agent_assigned` event; the card avatar renders the assigned agent's
// registry icon (gap G4 closure); the settings Agents group's inline
// add/edit/disable legs + the `agent.default_assigned` choice.
// Against the app AS SERVED, no mocked backend; registry fixtures go through
// the REAL parity endpoints (`POST /api/agents` — HumanUi channel), tickets
// through `POST /api/tickets` (no stage drives, no Go — the fixtures never
// touch the live-spawn paths, and the suite runs with KANBYTE_LIVE_SPAWN=false
// as a hard guardrail).
import { expect, test, type APIRequestContext } from '@playwright/test';

import { apiDelete, apiGet, apiPost, apiPut, type TicketResource } from './helpers/api';
import { uniqueSlug, uniqueTitle } from './helpers/fixtures';

interface AgentResource {
    name: string;
    role: string;
    model: string | null;
    icon: string | null;
    enabled: boolean;
}

/** The minimal settings entry the row-33 hygiene fix reads (the baseline of
 *  `agent.default_assigned`). */
interface SettingEntry {
    key: string;
    source: string;
    value: string | number | boolean | null;
}

/** Registers a registry agent through the parity endpoint (the fixture path). */
async function seedAgent(
    request: APIRequestContext,
    name: string,
    options: { role?: string; icon?: string | null; enabled?: boolean } = {},
): Promise<AgentResource> {
    const body = await apiPost<{ agent: AgentResource }>(request, '/api/agents', {
        name,
        role: options.role ?? 'the builder',
        icon: options.icon ?? null,
        enabled: options.enabled ?? true,
    });
    return body.agent;
}

test('assign from the board posts through the parity endpoint, the control reflects it, and History shows the event (row 31)', async ({
    page,
    request,
}) => {
    const agent = uniqueSlug('assignee');
    await seedAgent(request, agent);

    const title = uniqueTitle('assign');
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description: 'the assign-control fixture',
    });
    const reference = created.ticket.reference;

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // The Assign control starts at "unassigned" (the ticket carries none).
    const control = card.getByTestId(`assign-control-${reference}`);
    await expect(control).toBeVisible();
    await expect(control).toHaveValue('');

    // The dropdown lists the enabled registry agent + "unassigned".
    await expect(control.locator('option', { hasText: 'Unassigned' })).toHaveCount(1);
    await expect(control.locator('option', { hasText: agent })).toHaveCount(1);

    // Choosing the agent posts through the parity endpoint; the reload makes
    // the control reflect the server's assignment (never a local toggle).
    const assignResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' && response.url().includes(`/api/tickets/${reference}/assign-agent`),
    );
    await control.selectOption(agent);
    expect((await assignResponse).ok()).toBeTruthy();
    await expect(control).toHaveValue(agent);

    // The card-level placeholder is GONE — the avatar now carries the
    // assigned agent (gap G4 closure), and the assigned name shows beside it.
    await expect(card.getByTitle('Assigned agent — avatar source pending (gap G4)')).toHaveCount(0);
    await expect(card.getByTitle(agent).first()).toBeVisible();

    // History shows the `agent_assigned` event (actor human-UI — the UI
    // path; the detail is the D3 wire shape {agent, previous}).
    await card.getByRole('button', { name: 'History', exact: true }).click();
    const panel = card.getByTestId('history-panel');
    await expect(panel).toContainText('Agent assigned');
    await expect(panel).toContainText('human-UI');
    await expect(panel).toContainText(`"agent":"${agent}"`);
    await expect(panel).toContainText('"previous":null');
    await page.keyboard.press('Escape');

    // "Unassigned" clears through the SAME endpoint; the control reflects it
    // and the placeholder returns (the fallback rendering is unchanged).
    const clearResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' && response.url().includes(`/api/tickets/${reference}/assign-agent`),
    );
    await control.selectOption('');
    expect((await clearResponse).ok()).toBeTruthy();
    await expect(control).toHaveValue('');
    await expect(card.getByTitle('Assigned agent — avatar source pending (gap G4)')).toHaveCount(1);

    // The API agrees: the ticket resource carries no assignment.
    const ticket = await apiGet<{ ticket: TicketResource }>(request, `/api/tickets/${reference}`);
    expect(ticket.ticket.assigned_agent).toBeNull();
});

test("the card avatar renders the assigned agent's registry icon — gap G4 closed (row 32)", async ({
    page,
    request,
}) => {
    // A glyph-key icon renders the glyph (an svg avatar, no initials text)...
    const glyphAgent = uniqueSlug('glyphy');
    await seedAgent(request, glyphAgent, { icon: 'check' });
    // ...and a null icon keeps the documented initials fallback.
    const plainAgent = uniqueSlug('plain');
    await seedAgent(request, plainAgent, { icon: null });

    const glyphTicket = uniqueTitle('glyph avatar');
    const glyphCreated = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title: glyphTicket,
        description: 'the glyph-icon fixture',
    });
    const plainTicket = uniqueTitle('plain avatar');
    const plainCreated = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title: plainTicket,
        description: 'the initials-fallback fixture',
    });
    await apiPost(request, `/api/tickets/${glyphCreated.ticket.reference}/assign-agent`, { agent: glyphAgent });
    await apiPost(request, `/api/tickets/${plainCreated.ticket.reference}/assign-agent`, { agent: plainAgent });

    await page.goto('/');

    // The glyph avatar: the agent name as the avatar's title, an svg inside
    // (no initials text — the icon resolved from the registry).
    const glyphCard = page.getByTestId(`card-${glyphCreated.ticket.reference}`);
    const glyphAvatar = glyphCard.locator(`span[title="${glyphAgent}"]`).first();
    await expect(glyphAvatar).toBeVisible();
    await expect(glyphAvatar.locator('svg')).toHaveCount(1);
    await expect(glyphAvatar).not.toHaveText(/./);

    // The initials fallback: no icon ⇒ the deterministic initials (the
    // documented fallback — unknown/missing names keep it too).
    const initials = plainAgent
        .split('-')
        .filter((part) => part.length > 0)
        .map((part) => part[0])
        .slice(0, 2)
        .join('')
        .toUpperCase();
    const plainCard = page.getByTestId(`card-${plainCreated.ticket.reference}`);
    await expect(plainCard.locator(`span[title="${plainAgent}"]`).first()).toContainText(initials);
});

test('the settings Agents group adds, edits, disables, and removes registry agents (row 33)', async ({
    page,
    request,
}) => {
    // Hygiene (remediate-design-consistency-audit finding 6): capture the
    // `agent.default_assigned` baseline NOW — the pick below must be undone
    // BEFORE the agent removal, or the registry + settings carry a dangling
    // reference (the chain that forced settings.spec.ts's lenient baseline
    // restores).
    const settingsBody = await apiGet<{ settings: SettingEntry[] }>(request, '/api/settings');
    const defaultAssignedBaseline = settingsBody.settings.find((item) => item.key === 'agent.default_assigned');

    await page.goto('/settings');
    // The shell's Agents section (the registry groups drive the nav; the
    // Agents pane is not the default section).
    await page.getByTestId('settings-nav-agents').click();

    // The Agents pane renders with the registry sub-list (the choice item
    // `agent.default_assigned` lists in the group; the registry sub-list
    // starts empty — a fresh database starts empty).
    await expect(
        page.getByTestId('settings-pane-agents').getByRole('heading', { name: 'Agents', level: 2 }),
    ).toBeVisible();
    const list = page.getByTestId('agents-list');
    await expect(list).toBeVisible();
    await expect(page.getByTestId('settings-row-agent.default_assigned')).toBeVisible();

    // --- inline add (through POST /api/agents) ---
    const name = uniqueSlug('registry');
    await page.getByLabel('New agent name').fill(name);
    await page.getByLabel('New agent role').fill('the spec author');
    const addResponse = page.waitForResponse(
        (response) => response.request().method() === 'POST' && response.url().endsWith('/api/agents'),
    );
    await page.getByTestId('agents-add').click();
    expect((await addResponse).ok()).toBeTruthy();

    // The reload shows the new row (server is the source of truth).
    const row = page.getByTestId(`agents-row-${name}`);
    await expect(row).toBeVisible();
    await expect(row).toContainText('the spec author');

    // --- inline edit (through PATCH /api/agents/{name}) ---
    await row.getByTestId(`agents-edit-${name}`).click();
    await row.getByLabel(`Role of ${name}`).fill('the reviewer');
    const patchResponse = page.waitForResponse(
        (response) => response.request().method() === 'PATCH' && response.url().endsWith(`/api/agents/${name}`),
    );
    await row.getByTestId(`agents-save-${name}`).click();
    expect((await patchResponse).ok()).toBeTruthy();
    await expect(row).toContainText('the reviewer');

    // --- disable (the row stays, out of the pool) ---
    const toggleResponse = page.waitForResponse(
        (response) => response.request().method() === 'PATCH' && response.url().endsWith(`/api/agents/${name}`),
    );
    await row.getByTestId(`agents-toggle-${name}`).click();
    expect((await toggleResponse).ok()).toBeTruthy();
    await expect(row).toContainText('disabled');

    // The default-assigned choice lists the ENABLED pool only — the disabled
    // entry is not an option.
    const defaultRow = page.getByTestId('settings-row-agent.default_assigned');
    await expect(defaultRow.locator('select').locator('option', { hasText: name })).toHaveCount(0);

    // Re-enable so the choice can take it (the pool membership is validated
    // on save — cargo `api_settings`/`settings` carry the refusal legs). The
    // pick fires its PUT IMMEDIATELY (§9 — the select's change is the save
    // trigger; no sticky bar / Save click remains).
    await row.getByTestId(`agents-toggle-${name}`).click();
    await expect(row).not.toContainText('disabled');
    const putResponse = page.waitForResponse(
        (response) => response.request().method() === 'PUT' && response.url().includes('/api/settings/'),
    );
    await defaultRow.locator('select').selectOption(name);
    expect((await putResponse).ok()).toBeTruthy();
    await expect(defaultRow).toContainText(name);

    // --- hygiene: undo the default-assigned pick BEFORE the removal ---
    // (remediate-design-consistency-audit finding 6): the pick above points
    // `agent.default_assigned` at THIS agent — removing the agent without
    // resetting the key leaves a dangling reference behind (the chain that
    // forced settings.spec.ts's lenient baseline restores). Restore the
    // pre-test baseline leniently (file-tier semantics: PUT back / DELETE
    // otherwise — a refused restore leaves the key at its default, cleaner
    // than a stale reference).
    if (defaultAssignedBaseline?.source === 'file') {
        await apiPut(request, '/api/settings/agent.default_assigned', {
            value: String(defaultAssignedBaseline.value),
        }).catch(() => undefined);
    } else {
        await apiDelete(request, '/api/settings/agent.default_assigned').catch(() => undefined);
    }

    // --- remove (two-step confirm; through DELETE /api/agents/{name}) ---
    const removeRow = page.getByTestId(`agents-row-${name}`);
    await removeRow.getByTestId(`agents-remove-${name}`).click();
    const deleteResponse = page.waitForResponse(
        (response) => response.request().method() === 'DELETE' && response.url().endsWith(`/api/agents/${name}`),
    );
    await removeRow.getByTestId(`agents-remove-confirm-${name}`).click();
    expect((await deleteResponse).ok()).toBeTruthy();
    await expect(page.getByTestId(`agents-row-${name}`)).toHaveCount(0);

    // The API agrees: the registry no longer carries the entry.
    const registry = await apiGet<{ agents: AgentResource[] }>(request, '/api/agents');
    expect(registry.agents.some((entry) => entry.name === name)).toBeFalsy();
});

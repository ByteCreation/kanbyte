// Board display-layer click-throughs (Phase G4; checklist rows 1–5, 7, 9, 10,
// 13, 25). Against the app AS SERVED (binary front — the nginx-front leg is
// deferred to H1), no mocked backend: real SQLite, real services, real
// endpoints. Fixtures are seeded per test (unique titles/tags); assertions
// are scoped to the fixture under test.
import { expect, test } from '@playwright/test';

import { apiGet, apiPost, type TicketResource } from './helpers/api';
import { driveToStartedTasks, seedDependency, seedTodos, uniqueSlug, uniqueTitle } from './helpers/fixtures';

test('the board renders the six stage columns in pipeline order (row 1)', async ({ page }) => {
    await page.goto('/');

    const columns = page.locator('main > section');
    await expect(columns).toHaveCount(6);
    const headings = await columns.locator('h2').allTextContents();
    expect(headings).toEqual(['Brief', 'Spec', 'Tasks', 'Review', 'Test', 'Done']);
    // Empty columns still render (stable columns — the empty-column contract).
    for (const stage of ['Brief', 'Spec', 'Tasks', 'Review', 'Test', 'Done']) {
        await expect(page.locator(`section[aria-label="${stage} column"]`)).toBeVisible();
    }
});

test('the served head emits the Kb brand icon links (branding)', async ({ page }) => {
    await page.goto('/');
    // normalize-brand-name-and-add-logo D5: explicit icon <link> tags — SVG
    // primary + PNG fallback + apple-touch-icon, all pointing at the Kb mark.
    await expect(page.locator('link[rel="icon"][type="image/svg+xml"][href="/favicon.svg"]')).toHaveCount(1);
    await expect(
        page.locator('link[rel="icon"][type="image/png"][sizes="32x32"][href="/favicon-32x32.png"]'),
    ).toHaveCount(1);
    await expect(page.locator('link[rel="apple-touch-icon"][href="/apple-touch-icon.png"]')).toHaveCount(1);
});

test('the brand mark navigates home and refreshes on the homepage (branding §10 / D10)', async ({ page }) => {
    // Settings → click the brand mark → NAVIGATE to the homepage (the Board):
    // the generic rule — off `/`, the click goes home. The h1 + the accessible
    // name "Kanbyte" survive the nav (the pins at settings.spec:50 /
    // board.spec's header order / design-system.spec + history-sse's outside
    // clicks pass UNEDITED — §9.3).
    await page.goto('/settings');
    await page.getByRole('link', { name: 'Kanbyte', exact: true }).click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.locator('main > section')).toHaveCount(6);

    // Board → click the brand mark → DATA REFETCH (router.reload() — the
    // RECORDED choice, NOT a full browser reload): the observable is the
    // Inertia client-side GET to `/` (the x-inertia header — a document
    // navigation does not carry it); the page's server state re-fetches.
    const refetch = page.waitForEvent('request', (req) => {
        const url = new URL(req.url());
        return req.method() === 'GET' && url.pathname === '/' && req.headers()['x-inertia'] !== undefined;
    });
    await page.getByRole('link', { name: 'Kanbyte', exact: true }).click();
    await refetch;
});

test('the tag filter narrows the board and keeps the full vocabulary (row 2)', async ({ page, request }) => {
    const tag = uniqueSlug('e2e-filter');
    const firstTitle = uniqueTitle('filtered a');
    const secondTitle = uniqueTitle('filtered b');
    for (const title of [firstTitle, secondTitle]) {
        await apiPost(request, '/api/tickets', { title, description: 'tag fixture', tags: [tag] });
    }
    const controlTitle = uniqueTitle('unfiltered control');
    await apiPost(request, '/api/tickets', { title: controlTitle, description: 'tag fixture control' });

    await page.goto('/');

    // The chips list the FULL vocabulary (unfiltered).
    const filter = page.getByRole('navigation', { name: 'Tag filter' });
    await expect(filter.getByRole('link', { name: tag, exact: true })).toBeVisible();

    await filter.getByRole('link', { name: tag, exact: true }).click();
    await expect(page).toHaveURL(new RegExp(`[?&]tag=${tag.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`));

    // Exact-tag filtering: the tagged cards show, the untagged control hides.
    await expect(page.getByRole('heading', { name: firstTitle })).toBeVisible();
    await expect(page.getByRole('heading', { name: secondTitle })).toBeVisible();
    await expect(page.getByRole('heading', { name: controlTitle })).toHaveCount(0);

    // The filter never hides a tag from the filter itself (full vocabulary).
    await expect(filter.getByRole('link', { name: tag, exact: true })).toBeVisible();

    // "All" clears the filter.
    await filter.getByRole('link', { name: 'All', exact: true }).click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByRole('heading', { name: controlTitle })).toBeVisible();
});

test('card anatomy: title, tags, reference, summary, avatar (rows 3, 4, 7, 10)', async ({ page, request }) => {
    const title = uniqueTitle('anatomy');
    const description = 'The agent-generated stage summary rendered truncated under the title.';
    const created = await apiPost<{ ticket: TicketResource }>(request, '/api/tickets', {
        title,
        description,
        tags: ['alpha-tag', 'beta-tag'],
    });
    const reference = created.ticket.reference;

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // Title: 2-line truncated (the line-clamp mechanism + full text tooltip).
    const heading = card.locator('h3');
    await expect(heading).toHaveText(title);
    await expect(heading).toHaveClass(/line-clamp-2/);
    await expect(heading).toHaveAttribute('title', title);

    // Tag meta line (agent-generated tags).
    await expect(card.getByText('alpha-tag, beta-tag')).toBeVisible();

    // Reference element (KB-{n}, mono).
    await expect(card.locator('span.font-mono', { hasText: reference })).toBeVisible();

    // Truncated stage summary (the line-clamp mechanism).
    const summary = card.getByText(description);
    await expect(summary).toBeVisible();
    await expect(summary).toHaveClass(/line-clamp-4/);

    // Assigned avatar: the documented gap-G4 fallback placeholder (no avatar
    // read surface exists in the data model — F-1 decision 7).
    await expect(card.getByTitle('Assigned agent — avatar source pending (gap G4)')).toBeVisible();
});

test('card anatomy: dependency edges render on the card (row 5)', async ({ page, request }) => {
    const { reference } = await driveToStartedTasks(request, uniqueTitle('deps'));
    const { todoIds } = seedTodos(reference, { count: 2, statuses: ['future', 'future'] });
    seedDependency(todoIds[1], 'todo', todoIds[0]);

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();
    await expect(card).toContainText(`deps: ${todoIds[1]} → ${todoIds[0]}`);
});

test('artifact rows render with assigned-agent icons; record-only rows greyed (rows 9, 25)', async ({
    page,
    request,
}) => {
    const { reference } = await driveToStartedTasks(request, uniqueTitle('artifact rows'));
    const { todoIds } = seedTodos(reference, {
        count: 3,
        statuses: ['in-progress', 'record-only', 'future'],
        agent: 'Executor One',
    });

    await page.goto('/');
    const card = page.getByTestId(`card-${reference}`);
    await expect(card).toBeVisible();

    // One row per todo, keyed by its never-reused id.
    for (const todoId of todoIds) {
        await expect(card.getByTestId(`todo-row-${todoId}`)).toBeVisible();
        await expect(card.getByTestId(`todo-row-${todoId}`)).toContainText(todoId);
    }

    // Assigned-agent identity: initials avatar (deterministic from the name)
    // + the agent name (artifacts-and-todos R4). Exact matches — the name
    // span and the avatar both carry the agent name as their title, and the
    // row's concatenated text would break substring matching.
    const row = card.getByTestId(`todo-row-${todoIds[0]}`);
    await expect(row.getByText('Executor One', { exact: true })).toBeVisible();
    await expect(row.getByText('EO', { exact: true })).toBeVisible();

    // Record-only + future rows render GREYED (R3) and carry NO action
    // triggers (row 25 — the todo popup lives only on in-progress/paused
    // rows). The only button on a display-only row is the expand chevron —
    // pure client-side detail rendering, not an action control
    // (fix-board-control-gaps).
    await expect(card.getByTestId(`todo-row-${todoIds[1]}`)).toHaveClass(/text-zinc-400/);
    await expect(card.getByTestId(`todo-row-${todoIds[2]}`)).toHaveClass(/text-zinc-400/);
    for (const todoId of todoIds.slice(1)) {
        await expect(card.getByTestId(`todo-row-${todoId}`).locator('button')).toHaveCount(1);
    }
});

test('the New Brief dialog creates the opening Brief (row 13)', async ({ page, request }) => {
    const title = uniqueTitle('new brief');
    const description = 'Created through the board creation affordance.';

    await page.goto('/');
    await page.getByRole('button', { name: 'New Brief', exact: true }).click();
    await expect(page.getByPlaceholder('Title')).toBeVisible();
    await page.getByPlaceholder('Title').fill(title);
    await page.getByPlaceholder('Description').fill(description);
    await page.getByRole('button', { name: 'Create Brief', exact: true }).click();

    // The dialog closes and the board reloads with the new Brief card.
    await expect(page.getByPlaceholder('Title')).toHaveCount(0);
    await expect(
        page.locator('section[aria-label="Brief column"]').getByRole('heading', { name: title }),
    ).toBeVisible();

    // The ticket really exists through the parity endpoint (HumanUi channel).
    const body = await apiGet<{ tickets: TicketResource[] }>(request, '/api/tickets');
    const ticket = body.tickets.find((item) => item.title === title);
    expect(ticket, 'the New Brief dialog did not create the ticket').toBeDefined();
    expect(ticket?.stage).toBe('brief');
    expect(ticket?.status).toBe('pending');
});

test('the header renders the controls in the pinned order (reorder-board-header)', async ({ page }) => {
    await page.goto('/');

    // DOM order within the header (a narrow viewport WRAPS the controls while
    // preserving the order, so the sequence is layout-independent): brand →
    // Live → New Brief → tag filter → theme → gear (gear furthest right).
    // Scoped to the app header: the six stage columns each carry their own
    // <header>, and only the app header holds the brand <h1>.
    const order = await page
        .locator('header')
        .filter({ has: page.locator('h1') })
        .evaluate((header) => {
            const classify = (el: Element): string | null => {
                if (el.tagName === 'H1') {
                    return 'brand';
                }
                if (el.tagName === 'SPAN' && el.hasAttribute('title')) {
                    return 'live';
                }
                if (el.tagName === 'NAV' && el.getAttribute('aria-label') === 'Tag filter') {
                    return 'tag-filter';
                }
                if (el.tagName === 'BUTTON') {
                    if (el.getAttribute('data-testid') === 'open-settings') {
                        return 'gear';
                    }
                    if (/theme/i.test(el.getAttribute('aria-label') ?? '')) {
                        return 'theme';
                    }
                    if (el.textContent?.trim() === 'New Brief') {
                        return 'new-brief';
                    }
                }
                return null;
            };
            const seen: string[] = [];
            for (const el of header.querySelectorAll('*')) {
                const kind = classify(el);
                if (kind !== null && !seen.includes(kind)) {
                    seen.push(kind);
                }
            }
            return seen;
        });
    expect(order).toEqual(['brand', 'live', 'new-brief', 'tag-filter', 'theme', 'gear']);
});

// Todo-popup click-throughs (Phase G4; checklist rows 22–25, 28, 30): pause,
// resume, send-message, the description edit (fix-board-control-gaps), the
// record-only display-only rule, the dependency-blocked resume refusal
// (row 23's guard + row 28's 422 toast surfacing), and the artifact-row
// chevron's client-only expand/collapse (no network).
//
// Seeding constraint: todos are agent-minted — there is NO API create-todo
// path — so the fixture todos are seeded through e2e/seed.mjs (direct SQLite
// against the throwaway test database; the repository-level seeding pattern
// tests/contract.rs uses). Test infrastructure, not a mocked backend.
import { expect, test, type APIRequestContext } from '@playwright/test';

import { apiGet, apiPatch, type TodoResource } from './helpers/api';
import { driveToStartedTasks, seedDependency, seedTodos, uniqueTitle } from './helpers/fixtures';

async function todoStatus(request: APIRequestContext, todoId: string): Promise<string> {
    const body = await apiGet<{ todos: TodoResource[] }>(request, '/api/todos');
    const todo = body.todos.find((item) => item.id === todoId);
    expect(todo, `todo ${todoId} does not exist`).toBeDefined();
    return todo?.status ?? '';
}

test('the todo popup pauses an in-progress todo and the pause icon resumes it (rows 22, 23)', async ({
    page,
    request,
}) => {
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('todo popup'));
    const { todoIds } = seedTodos(tasksReference, { count: 1, statuses: ['in-progress'], agent: 'Executor One' });
    const todoId = todoIds[0];

    await page.goto('/');
    const card = page.getByTestId(`card-${tasksReference}`);
    const row = card.getByTestId(`todo-row-${todoId}`);
    await expect(row).toBeVisible();

    // The in-progress row's edit control (pencil) opens the popup.
    await row.getByRole('button', { name: `Edit todo ${todoId}`, exact: true }).click();
    await expect(row.getByRole('button', { name: 'Pause this todo', exact: true })).toBeVisible();
    await row.getByRole('button', { name: 'Pause this todo', exact: true }).click();

    // The icon swap comes from the server's status after reload: the pause
    // icon IS the resume control ("pressing it again SHALL resume").
    await expect(card.getByRole('button', { name: `Resume todo ${todoId}`, exact: true })).toBeVisible();
    expect(await todoStatus(request, todoId)).toBe('paused');

    // One press posts resume — back to in-progress (pencil again).
    await card.getByRole('button', { name: `Resume todo ${todoId}`, exact: true }).click();
    await expect(card.getByRole('button', { name: `Edit todo ${todoId}`, exact: true })).toBeVisible();
    expect(await todoStatus(request, todoId)).toBe('in-progress');
});

test('the todo popup sends a message to the executing agent (row 24)', async ({ page, request }) => {
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('todo message'));
    const { todoIds } = seedTodos(tasksReference, { count: 1, statuses: ['in-progress'], agent: 'Executor One' });
    const todoId = todoIds[0];
    const message = 'please re-check the migration order';

    await page.goto('/');
    const card = page.getByTestId(`card-${tasksReference}`);
    const row = card.getByTestId(`todo-row-${todoId}`);
    await expect(row).toBeVisible();

    await row.getByRole('button', { name: `Edit todo ${todoId}`, exact: true }).click();
    await row.getByRole('button', { name: 'Send message…', exact: true }).click();
    await row.getByPlaceholder('Type the prompt for the executing agent…').fill(message);
    await row.getByRole('button', { name: 'Send', exact: true }).click();

    // The row stays in-progress (the channel is event-only)...
    await expect(card.getByRole('button', { name: `Edit todo ${todoId}`, exact: true })).toBeVisible();
    expect(await todoStatus(request, todoId)).toBe('in-progress');

    // ...and the prompt is logged as message_injected on the owning ticket.
    const body = await apiGet<{ history: { events: { kind: string; detail: string; actor: string }[] } }>(
        request,
        `/api/tickets/${tasksReference}/history`,
    );
    const injected = body.history.events.find((event) => event.kind === 'message_injected');
    expect(injected, 'the todo message logged no message_injected event').toBeDefined();
    expect(injected?.detail).toBe(`message for the executing agent of todo ${todoId}: ${message}`);
    expect(injected?.actor).toBe('human-UI');
});

test("the todo popup edits an in-progress todo's description (row 30)", async ({ page, request }) => {
    // skipGo: the popup needs no execution start (a pending Tasks card
    // renders identical todo rows) — and no live-spawn attempt.
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('todo description'), undefined, true);
    const { todoIds } = seedTodos(tasksReference, { count: 1, statuses: ['in-progress'], agent: 'Executor One' });
    const todoId = todoIds[0];
    const description = 'blocked on the migration order — needs a re-run';

    await page.goto('/');
    const card = page.getByTestId(`card-${tasksReference}`);
    const row = card.getByTestId(`todo-row-${todoId}`);
    await expect(row).toBeVisible();

    // The popup's third option opens the description textarea...
    await row.getByRole('button', { name: `Edit todo ${todoId}`, exact: true }).click();
    await row.getByRole('button', { name: 'Edit description…', exact: true }).click();
    await row.getByPlaceholder("Type the todo's description — a blocker note or refinement…").fill(description);
    await row.getByRole('button', { name: 'Save', exact: true }).click();

    // ...the reload shows the new text (the server is the truth)...
    await expect(row).toContainText(description);
    // ...the row stays in-progress (an edit is not a status move)...
    expect(await todoStatus(request, todoId)).toBe('in-progress');
    // ...and the edit is logged as todo_description_updated on the owning
    // ticket through the EXISTING endpoint (no new endpoint/scope/event).
    const body = await apiGet<{ history: { events: { kind: string; actor: string }[] } }>(
        request,
        `/api/tickets/${tasksReference}/history`,
    );
    const updated = body.history.events.find((event) => event.kind === 'todo_description_updated');
    expect(updated, 'the description edit logged no todo_description_updated event').toBeDefined();
    expect(updated?.actor).toBe('human-UI');
});

test('artifact rows expand to full todo details without any network call (row 9 anatomy)', async ({
    page,
    request,
}) => {
    // skipGo: the chevron is pure client-side rendering — no execution
    // start needed (and no live-spawn attempt).
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('chevron'), undefined, true);
    const { todoIds } = seedTodos(tasksReference, { count: 1, statuses: ['in-progress'], agent: 'Executor One' });
    const todoId = todoIds[0];
    const description =
        'a deliberately long description that the collapsed row truncates — the expanded panel shows it in full, untruncated';

    // Give the todo a full description through the real endpoint (the seeded
    // row carries none), then load the board carrying it.
    await apiPatch(request, `/api/todos/${todoId}`, { description });

    await page.goto('/');
    const card = page.getByTestId(`card-${tasksReference}`);
    const row = card.getByTestId(`todo-row-${todoId}`);
    await expect(row).toBeVisible();

    // Expansion is pure client-side rendering of the card payload: track
    // every request the page makes around it.
    const requests: string[] = [];
    page.on('request', (req) => requests.push(`${req.method()} ${req.url()}`));

    await row.getByRole('button', { name: `Expand todo ${todoId}`, exact: true }).click();
    const detail = row.getByTestId(`todo-detail-${todoId}`);
    await expect(detail).toBeVisible();
    await expect(detail).toContainText(todoId); // full id
    await expect(detail).toContainText('in-progress'); // status
    await expect(detail).toContainText('Executor One'); // assigned agent
    await expect(detail).toContainText(description); // untruncated description

    // Pressing the chevron again collapses the row.
    await row.getByRole('button', { name: `Collapse todo ${todoId}`, exact: true }).click();
    await expect(detail).toHaveCount(0);

    expect(requests, 'expanding/collapsing made a network call').toEqual([]);
});

test('resuming a dependency-blocked todo is refused and the refusal toasts (rows 23, 28)', async ({
    page,
    request,
}) => {
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('blocked resume'));
    const { todoIds } = seedTodos(tasksReference, { count: 2, statuses: ['in-progress', 'paused'] });
    const [blockerId, blockedId] = todoIds;
    seedDependency(blockedId, 'todo', blockerId);

    await page.goto('/');
    const card = page.getByTestId(`card-${tasksReference}`);
    const row = card.getByTestId(`todo-row-${blockedId}`);
    await expect(row).toBeVisible();

    // The paused row's resume control refuses while the prerequisite is open.
    await card.getByRole('button', { name: `Resume todo ${blockedId}`, exact: true }).click();

    // The API's 422 message surfaces verbatim through the toast channel.
    const toasts = page.getByTestId('action-toasts');
    await expect(toasts).toBeVisible();
    await expect(toasts).toContainText(`todo ${blockedId} is blocked — prerequisite(s) not satisfied`);

    // The row stays paused (the refusal changed nothing).
    await expect(card.getByRole('button', { name: `Resume todo ${blockedId}`, exact: true })).toBeVisible();
    expect(await todoStatus(request, blockedId)).toBe('paused');
});

test('record-only and future rows carry no triggers; complete rows stay display-only (row 25)', async ({
    page,
    request,
}) => {
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('display-only rows'));
    const { todoIds } = seedTodos(tasksReference, { count: 3, statuses: ['record-only', 'future', 'complete'] });

    await page.goto('/');
    const card = page.getByTestId(`card-${tasksReference}`);
    for (const todoId of todoIds) {
        const row = card.getByTestId(`todo-row-${todoId}`);
        await expect(row).toBeVisible();
        // No edit/resume trigger on display-only rows (the popup lives only
        // on in-progress/paused rows of actionable cards). The row's only
        // button is the expand chevron — pure client-side detail rendering,
        // not an action control (fix-board-control-gaps).
        await expect(row.locator('button')).toHaveCount(1);
        await expect(row.getByRole('button', { name: `Expand todo ${todoId}`, exact: true })).toBeVisible();
    }
    // Record-only + future render greyed (R3); complete renders its check icon.
    await expect(card.getByTestId(`todo-row-${todoIds[0]}`)).toHaveClass(/text-zinc-400/);
    await expect(card.getByTestId(`todo-row-${todoIds[1]}`)).toHaveClass(/text-zinc-400/);
    await expect(card.getByTestId(`todo-row-${todoIds[2]}`)).not.toHaveClass(/text-zinc-400/);
});

test('a status transition through the API is visible on the board (agent-path fixture leg)', async ({
    page,
    request,
}) => {
    // The executing agents drive todo lifecycle through PATCH status (the
    // agent-API-only endpoint); the UI must show the result on reload — the
    // dual-channel visibility api-parity R4 pins (agent write visible to UI).
    const { tasksReference } = await driveToStartedTasks(request, uniqueTitle('status visibility'));
    const { todoIds } = seedTodos(tasksReference, { count: 1, statuses: ['future'] });
    const todoId = todoIds[0];

    await page.goto('/');
    const row = page.getByTestId(`card-${tasksReference}`).getByTestId(`todo-row-${todoId}`);
    await expect(row).toBeVisible();
    // future: display-only — no edit trigger; the only button is the
    // client-only expand chevron (fix-board-control-gaps).
    await expect(row.locator('button')).toHaveCount(1);
    await expect(row.getByRole('button', { name: `Expand todo ${todoId}`, exact: true })).toBeVisible();

    await apiPatch(request, `/api/todos/${todoId}/status`, { status: 'in-progress' });
    await page.reload();
    await expect(row.getByRole('button', { name: `Edit todo ${todoId}`, exact: true })).toBeVisible();
});

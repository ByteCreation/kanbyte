// Fixtures + shared drivers for the e2e suite (Phase G4).
//
// Seeding constraint (documented): todos are agent-minted — there is NO API
// create-todo path — so the todo-popup click-throughs, the stall badge, and
// the Done-card fixture seed their rows through `e2e/seed.mjs` (direct SQLite
// against the throwaway test database). This is test infrastructure, NOT a
// mocked backend: the app under test is the real binary with real services.
// The same repository-level seeding pattern tests/contract.rs uses.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, type APIRequestContext, type Locator, type Page } from '@playwright/test';

import { apiGet, apiPost, type TicketResource } from './api';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

/** The throwaway e2e database file (kept in sync with playwright.config.ts). */
export function e2eDatabaseFile(): string {
    const configured = process.env['E2E_DB_FILE'] ?? 'storage/app/e2e.sqlite';
    return path.isAbsolute(configured) ? configured : path.join(REPO_ROOT, configured);
}

function seed(args: string[]): Record<string, unknown> {
    const output = execFileSync('node', ['e2e/seed.mjs', ...args], {
        cwd: REPO_ROOT,
        env: { ...process.env, E2E_DB_PATH: e2eDatabaseFile() },
        encoding: 'utf8',
    });
    return JSON.parse(output) as Record<string, unknown>;
}

export interface SeededTodos {
    artifactId: number;
    todoIds: string[];
}

/** Seeds one artifact (created when absent) + N todos on a ticket. */
export function seedTodos(
    ticketReference: string,
    options: { count?: number; statuses?: string[]; agent?: string; lineage?: string } = {},
): SeededTodos {
    const args = ['todos', '--ticket', ticketReference];
    args.push('--count', String(options.count ?? 1));
    for (const status of options.statuses ?? []) {
        args.push('--status', status);
    }
    if (options.agent !== undefined) {
        args.push('--agent', options.agent);
    }
    if (options.lineage !== undefined) {
        args.push('--lineage', options.lineage);
    }
    const result = seed(args);
    return { artifactId: result['artifactId'] as number, todoIds: result['todoIds'] as string[] };
}

/** Seeds a todo→todo / todo→ticket gating edge (the card's deps element). */
export function seedDependency(blockedTodoId: string, targetKind: 'todo' | 'ticket', target: string): void {
    seed(['dependency', '--blocked', blockedTodoId, '--target-kind', targetKind, '--target', target]);
}

/** Seeds an agent_runs row for a ticket (the stall badge reads stalled runs). */
export function seedStalledRun(ticketReference: string): number {
    const result = seed(['run', '--ticket', ticketReference]);
    return result['runId'] as number;
}

/** Seeds an agent_runs row for a ticket with an OpenCode session on record
 * (the session-recovery legs — add-session-recovery). `status` defaults to
 * `active`; `role` absent ⇒ the OWNING run (role null); `session` is the
 * OpenCode session id the e2e shim's rules answer for — a `_gone`/`_archived`
 * suffix selects the recovery REFUSAL branches (unavailable session). */
export function seedRun(
    ticketReference: string,
    options: { status?: string; role?: string; session?: string } = {},
): number {
    const args = ['run', '--ticket', ticketReference, '--run-status', options.status ?? 'active'];
    if (options.role !== undefined) {
        args.push('--role', options.role);
    }
    if (options.session !== undefined) {
        args.push('--session', options.session);
    }
    const result = seed(args);
    return result['runId'] as number;
}

// --- API-side drivers -------------------------------------------------------

/** Issues a scoped token via POST /api/tokens (HumanUi carries tokens:admin). */
export async function issueScopedToken(request: APIRequestContext, name: string, scopes: string[]): Promise<string> {
    const body = await apiPost<{ token: { token: string } }>(request, '/api/tokens', { name, scopes });
    return body['token']['token'];
}

/** A unique fixture title (fixtures are deterministic per test; titles never collide). */
export function uniqueTitle(prefix: string): string {
    return `${prefix} ${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

/** A unique single-token fixture value (tags/query params — no spaces). */
export function uniqueSlug(prefix: string): string {
    return `${prefix}-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
}

/** The newest ticket with an exact title (the fixture currently under test). */
export async function findTicketByTitle(request: APIRequestContext, title: string): Promise<TicketResource> {
    const body = await apiGet<{ tickets: TicketResource[] }>(request, '/api/tickets');
    const matches = body.tickets.filter((ticket) => ticket.title === title);
    expect(matches.length > 0, `no ticket titled "${title}" exists`).toBeTruthy();
    return matches[matches.length - 1];
}

/** Drives a fresh chain Brief → Spec → Tasks, Tasks started (Go). Returns
 *  refs. `skipGo` leaves the Tasks ticket PENDING — the todo-popup fixtures
 *  need no execution start (pending Tasks cards render identical todo rows),
 *  and skipping the leg avoids a live-spawn attempt (fix-board-control-gaps
 *  e2e note). Existing callers keep the started default. */
export async function driveToStartedTasks(
    request: APIRequestContext,
    title: string,
    token?: string,
    skipGo = false,
): Promise<{ briefReference: string; specReference: string; tasksReference: string }> {
    const brief = await apiPost<{ ticket: TicketResource }>(
        request,
        '/api/tickets',
        { title, description: 'e2e fixture chain' },
        token,
    );
    const briefReference = brief.ticket.reference;
    await apiPost(request, `/api/tickets/${briefReference}/green-light`, undefined, token);
    const spec = await apiPost<{ ticket: TicketResource }>(
        request,
        `/api/tickets/${briefReference}/create-spec`,
        undefined,
        token,
    );
    const specReference = spec.ticket.reference;
    const tasks = await apiPost<{ ticket: TicketResource }>(
        request,
        `/api/tickets/${specReference}/create-tasks`,
        undefined,
        token,
    );
    const tasksReference = tasks.ticket.reference;
    if (!skipGo) {
        await apiPost(request, `/api/tickets/${tasksReference}/go`, undefined, token);
    }
    return { briefReference, specReference, tasksReference };
}

/** Drives a chain all the way to a terminal Done ticket (the Done-card fixture). */
export async function driveToDone(request: APIRequestContext, title: string): Promise<TicketResource> {
    const { tasksReference } = await driveToStartedTasks(request, title);
    // execution-complete requires the Tasks artifact to carry ≥1 actionable,
    // fully complete todo — seeded complete (fixture tooling, not a mock).
    seedTodos(tasksReference, { count: 2, statuses: ['complete'] });
    const review = await apiPost<{ ticket: TicketResource }>(
        request,
        `/api/tickets/${tasksReference}/execution-complete`,
    );
    const test = await apiPost<{ ticket: TicketResource }>(
        request,
        `/api/tickets/${review.ticket.reference}/review-outcome`,
        { outcome: 'advance' },
    );
    const done = await apiPost<{ ticket: TicketResource }>(
        request,
        `/api/tickets/${test.ticket.reference}/test-outcome`,
        { outcome: 'advance' },
    );
    return done.ticket;
}

// --- UI-side helpers ---------------------------------------------------------

/** Clicks a control and resolves with the parity endpoint's JSON response.
 *  The URL regex anchors the endpoint (a bare substring would also match the
 *  ticket-creation path for every `/api/tickets/...` trigger). */
export async function clickControl<T>(page: Page, trigger: Locator, urlPattern: RegExp): Promise<T> {
    const responsePromise = page.waitForResponse(
        (response) => urlPattern.test(response.url()) && response.request().method() === 'POST',
    );
    await trigger.click();
    const response = await responsePromise;
    expect(response.ok(), `POST ${urlPattern} failed: ${response.status()}`).toBeTruthy();
    return (await response.json()) as T;
}

/** Opens the New Brief dialog and creates the opening Brief (ticket-lifecycle R1). */
export async function createBriefViaDialog(page: Page, title: string, description: string): Promise<string> {
    await page.goto('/');
    await page.getByRole('button', { name: 'New Brief', exact: true }).click();
    await page.getByPlaceholder('Title').fill(title);
    await page.getByPlaceholder('Description').fill(description);
    const body = await clickControl<{ ticket: TicketResource }>(
        page,
        page.getByRole('button', { name: 'Create Brief', exact: true }),
        /\/api\/tickets$/,
    );
    return body.ticket.reference;
}

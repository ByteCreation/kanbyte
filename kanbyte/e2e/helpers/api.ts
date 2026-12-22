// Typed API client for the e2e suite (Phase G4).
//
// The suite drives the app AS SERVED (no mocked backend — platform-and-testing
// R4): these helpers talk to the real parity endpoints with Playwright's
// APIRequestContext. Two channels are used, exactly like the cargo contract
// harness (tests/contract/parity.rs):
//
// - NO bearer token ⇒ the HumanUi channel (all scopes; gap G5) — the UI path;
// - a scoped token (issued via POST /api/tokens) ⇒ its declared agent channel.
import { expect, type APIRequestContext } from '@playwright/test';

export interface TicketResource {
    db_id: number;
    reference: string;
    title: string;
    description: string;
    stage: string;
    status: string;
    tags: string[];
    /** The assigned registry agent's name (add-agent-registry), or null when
     * unassigned. */
    assigned_agent: string | null;
}

export interface EventRow {
    seq: number;
    kind: string;
    stage: string | null;
    actor: string;
    detail: string;
    occurred_at: string;
}

export interface TodoResource {
    db_id: number;
    id: string;
    status: string;
    assigned_agent: string | null;
    artifact_id: number;
    ticket_reference: string | null;
    lineage_todo_id: string | null;
}

function authHeaders(token?: string): Record<string, string> | undefined {
    return token === undefined ? undefined : { Authorization: `Bearer ${token}` };
}

/** GET — asserts a 2xx and returns the parsed JSON body. */
export async function apiGet<T>(request: APIRequestContext, path: string, token?: string): Promise<T> {
    const response = await request.get(path, { headers: authHeaders(token) });
    expect(response.ok(), `GET ${path} failed: ${response.status()}`).toBeTruthy();
    return (await response.json()) as T;
}

/** POST — asserts a 2xx and returns the parsed JSON body. Body optional. */
export async function apiPost<T = Record<string, never>>(
    request: APIRequestContext,
    path: string,
    body?: unknown,
    token?: string,
): Promise<T> {
    const response = await request.post(path, {
        headers: { ...authHeaders(token), 'Content-Type': 'application/json' },
        data: body === undefined ? undefined : JSON.stringify(body),
    });
    expect(response.ok(), `POST ${path} failed: ${response.status()}`).toBeTruthy();
    return (await response.json()) as T;
}

/** PATCH — asserts a 2xx and returns the parsed JSON body. */
export async function apiPatch<T = Record<string, never>>(
    request: APIRequestContext,
    path: string,
    body: unknown,
    token?: string,
): Promise<T> {
    const response = await request.patch(path, {
        headers: { ...authHeaders(token), 'Content-Type': 'application/json' },
        data: JSON.stringify(body),
    });
    expect(response.ok(), `PATCH ${path} failed: ${response.status()}`).toBeTruthy();
    return (await response.json()) as T;
}

/** PUT — asserts a 2xx and returns the parsed JSON body. */
export async function apiPut<T = Record<string, never>>(
    request: APIRequestContext,
    path: string,
    body: unknown,
    token?: string,
): Promise<T> {
    const response = await request.put(path, {
        headers: { ...authHeaders(token), 'Content-Type': 'application/json' },
        data: JSON.stringify(body),
    });
    expect(response.ok(), `PUT ${path} failed: ${response.status()}`).toBeTruthy();
    return (await response.json()) as T;
}

/** DELETE — asserts a 2xx and returns the parsed JSON body. */
export async function apiDelete<T = Record<string, never>>(
    request: APIRequestContext,
    path: string,
    token?: string,
): Promise<T> {
    const response = await request.delete(path, { headers: authHeaders(token) });
    expect(response.ok(), `DELETE ${path} failed: ${response.status()}`).toBeTruthy();
    return (await response.json()) as T;
}

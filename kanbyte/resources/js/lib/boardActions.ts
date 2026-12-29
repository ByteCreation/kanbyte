// Board control actions (Phase F-2): ONE fetch helper + ONE error surface
// for every control (stage actions, green light, delete, review/update
// prompts, todo popup).
//
// Error surfacing (F-2 decision): the API is the source of truth — a refused
// action (409 Done, 422 guard, 401/403 auth) carries the reason verbatim,
// and every failure surfaces through the SAME channel: an action toast
// (see ActionToasts). Consistent across all controls; dialogs/popups keep
// their state open on failure so the user can correct and retry.
//
// Thin client (decision 9): these helpers only CALL parity endpoints — no
// UI-only state changes, no client-side guard logic beyond what the board
// payload already shows (the payload's stage/status drive which controls
// render; the API enforces the rest).

type Listener = (message: string) => void;

const listeners = new Set<Listener>();

/** Pushes an error message to every subscribed toast surface. */
export function reportActionError(message: string): void {
    for (const listener of listeners) {
        listener(message);
    }
}

/** Subscribes to the error channel; returns the unsubscribe function. */
export function subscribeToActionErrors(listener: Listener): () => void {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
}

/** The structured config-prerequisite refusal body (enforce-config-
 *  dependencies): the unset prerequisite's key + label + the settings
 *  section it lives in — the frontend link's destination
 *  (`/settings?section={slug(section)}`) and accessible name. ADDITIVE on
 *  the 422 wire (the top-level `message` shape is unchanged). */
export interface PrerequisiteRef {
    key: string;
    label: string;
    section: string;
}

/**
 * Pulls the user-facing message out of an API error body: the top-level
 * `message` (abort/guard errors), else the first validation error, else the
 * fallback.
 */
export function extractErrorMessage(body: unknown, status: number, fallback: string): string {
    if (body !== null && typeof body === 'object') {
        const record = body as Record<string, unknown>;
        if (typeof record['message'] === 'string') {
            return record['message'];
        }
        const errors = record['errors'];
        if (errors !== null && typeof errors === 'object') {
            const first = Object.values(errors as Record<string, unknown>).find(
                (messages) => Array.isArray(messages) && messages.length > 0,
            );
            if (first !== undefined) {
                return String((first as unknown[])[0]);
            }
        }
    }
    return fallback.replace('{status}', String(status));
}

/**
 * Pulls the structured config-prerequisite body (enforce-config-dependencies)
 * out of an API error body: the additive `prerequisite` {key, label, section}
 * fields, else undefined (every other refusal — the toast-only channel is
 * unchanged). Shape-checked field by field — a malformed body never yields a
 * broken link.
 */
function extractPrerequisite(body: unknown): PrerequisiteRef | undefined {
    if (body === null || typeof body !== 'object') {
        return undefined;
    }
    const prerequisite = (body as Record<string, unknown>)['prerequisite'];
    if (prerequisite === null || typeof prerequisite !== 'object') {
        return undefined;
    }
    const record = prerequisite as Record<string, unknown>;
    if (
        typeof record['key'] !== 'string' ||
        typeof record['label'] !== 'string' ||
        typeof record['section'] !== 'string'
    ) {
        return undefined;
    }
    return { key: record['key'], label: record['label'], section: record['section'] };
}

/**
 * Merges caller-supplied headers over the JSON defaults. `RequestInit`
 * headers may be a `Headers` instance, a `[name, value][]` list, or a plain
 * record — a blind spread would turn the first two into numeric index keys,
 * so each shape is normalized into a record first.
 */
function mergeHeaders(init?: RequestInit): Record<string, string> {
    const merged: Record<string, string> = {
        'Content-Type': 'application/json',
        Accept: 'application/json',
    };
    const incoming = init?.headers;
    if (incoming instanceof Headers) {
        incoming.forEach((value, key) => {
            merged[key] = value;
        });
    } else if (Array.isArray(incoming)) {
        for (const [key, value] of incoming) {
            merged[key] = value;
        }
    } else if (incoming !== undefined) {
        Object.assign(merged, incoming);
    }
    return merged;
}

/** The outcome of one control action: `ok`, plus the failure's user-facing
 *  message (the API's reason verbatim, or the fallback) — null on success.
 *  The detailed variant (save-behaviour unification §9.3) lets a caller
 *  report a failure ON THE FIELD that triggered it (the per-row indicator)
 *  while the shared toast channel still carries it. `prerequisite` rides a
 *  config-prerequisite refusal (enforce-config-dependencies) — the unset
 *  prerequisite's {key, label, section} for the actionable link. */
export interface ActionResult {
    ok: boolean;
    message: string | null;
    prerequisite?: PrerequisiteRef;
}

/**
 * Performs one control action against a parity endpoint (plain fetch — the
 * API group is CSRF-exempt and no bearer token ⇒ the HumanUi channel, the
 * same path the agent API uses; decision 9). Returns true on success; on
 * ANY failure (HTTP error or network) the API's message — or a network
 * fallback — is reported to the toast channel and false is returned, so the
 * caller keeps its UI state (dialog open, button re-enabled).
 */
export async function performAction(
    url: string,
    init?: RequestInit,
    fallback = 'Action failed ({status}).',
): Promise<boolean> {
    return (await performActionDetailed(url, init, fallback)).ok;
}

/**
 * The detailed twin of `performAction`: the SAME fetch + the SAME shared
 * toast channel on failure, but it ALSO returns the failure's message so a
 * caller can surface it per-field (the settings rows' green/red indicator —
 * save-behaviour unification §9.3: "red = failed, carrying the API's
 * message"). The success path returns `{ok: true, message: null}`.
 */
export async function performActionDetailed(
    url: string,
    init?: RequestInit,
    fallback = 'Action failed ({status}).',
): Promise<ActionResult> {
    try {
        const response = await fetch(url, {
            ...init,
            headers: mergeHeaders(init),
        });
        if (!response.ok) {
            const body = await response.json().catch(() => null);
            const message = extractErrorMessage(body, response.status, fallback);
            reportActionError(message);
            return { ok: false, message, prerequisite: extractPrerequisite(body) };
        }
        return { ok: true, message: null };
    } catch {
        const message = 'Network error — the board could not reach the API.';
        reportActionError(message);
        return { ok: false, message };
    }
}

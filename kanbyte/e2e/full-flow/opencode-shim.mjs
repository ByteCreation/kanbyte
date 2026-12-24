#!/usr/bin/env node
// RECORDING OpenCode shim for the full-flow suite (add-e2e-flow-suite; design D3).
//
// WHY THIS EXISTS: the full-flow walk drives the REAL OpenCode adapter (the
// app's real spawn/rename/prompt/archive machinery) — but the developer's
// `.env` points OPENCODE_API_URL at the REAL local server, and the isolation
// contract (D1) forbids the suite from touching it (no real sessions, no
// strays). This shim stands in for the EXTERNAL OpenCode server only — the
// app under test is still the real binary with real SQLite, real services,
// real endpoints (the R4 "no mocked backend" spirit, the same adjudication as
// the Playwright suite's stateless shim — which is NOT modified: its specs
// rely on the deterministic `ses_e2e_new`).
//
// Extensions over the Playwright shim (design D3):
//
//   1. SEQUENTIAL session ids — `ses_ff_1`, `ses_ff_2`, … (the deterministic
//      id would collapse the owning + roster sessions into one, breaking the
//      naming/archive assertions).
//   2. JSONL RECORDING to E2E_SHIM_LOG — one JSON object per line:
//        {event:"create",  id, title, parentID?, thinking?, model?}
//        {event:"rename",  id, title}
//        {event:"prompt",  id, chars, marker:{owning, apiBase, hasAuthLine, heartbeatRunId?}}
//        {event:"archive", id}
//      The prompt marker records ONLY the connection-header's safe facts —
//      whether the owning-agent prefix is present, the `KanByte API:` base,
//      the auth-line PRESENCE (never the bearer token — N2 hygiene), and the
//      heartbeat run id. The recording is the evidence for session naming,
//      stage-prompt delivery, the pin chain (the create body's model), the
//      thinking metadata, and the Done close (every created id archived).
//
// Availability rules PRESERVED from the Playwright shim (rule-based on the
// session id): `_gone` suffix → 404; `_archived` suffix → 200 carrying a
// `time.archived` stamp; otherwise the session record answers 200 (live, or
// archived once this shim has seen the soft-archive PATCH) — an unknown id
// 404s (the real server's SessionNotFoundError shape).
//
// Auth is ignored (the adapter sends basic auth; the shim does not care).
//
// LIFETIME: webserver.sh `exec`s the app (no trap can reach this child), so
// the shim self-exits when the app dies: it polls the app's /up health
// endpoint and exits after three consecutive failures (past a boot grace).
//
// Usage: node e2e/full-flow/opencode-shim.mjs <shim-port> <app-port>
// Env:   E2E_SHIM_LOG — the JSONL recording path (required).

import { createServer } from 'node:http';
import { appendFileSync } from 'node:fs';

const shimPort = Number(process.argv[2]);
const appPort = Number(process.argv[3]);
const logPath = process.env.E2E_SHIM_LOG;

if (!shimPort || !appPort || !logPath) {
    console.error('opencode-shim: usage: node opencode-shim.mjs <shim-port> <app-port> (E2E_SHIM_LOG required)');
    process.exit(1);
}

/** The created sessions: id → {title, parentID, thinking, model, archived}. */
const sessions = new Map();
let sessionCounter = 0;

function record(event) {
    appendFileSync(logPath, `${JSON.stringify({ ...event, at: new Date().toISOString() })}\n`);
}

/** The connection-header marker facts — safe fields only (never the token). */
function promptMarker(text) {
    const marker = {
        owning: text.startsWith('You are the owning KanByte agent for ticket'),
        apiBase: null,
        hasAuthLine: text.includes('Authenticate with: Authorization: Bearer'),
        heartbeatRunId: null,
    };
    const base = text.match(/KanByte API: ([^\n]*)/);
    if (base) {
        marker.apiBase = base[1];
    }
    const heartbeat = text.match(/POST [^\s]*\/agent-runs\/(\d+)\/heartbeat/);
    if (heartbeat) {
        marker.heartbeatRunId = heartbeat[1];
    }
    return marker;
}

function sessionResponse(id, session) {
    const time = { created: 1700000000000 };
    if (session.archived) {
        time.archived = Date.now();
    }
    return { data: { id, title: session.title, parentID: session.parentID ?? null, time } };
}

const server = createServer((req, res) => {
    const url = req.url ?? '';
    const chunks = [];
    req.on('data', (chunk) => chunks.push(chunk));
    req.on('end', () => {
        res.setHeader('content-type', 'application/json');
        const method = req.method;
        let body = {};
        if (chunks.length > 0) {
            try {
                body = JSON.parse(Buffer.concat(chunks).toString('utf8'));
            } catch {
                body = {};
            }
        }

        // The boot/liveness probe (webserver.sh + the harness wait on it).
        if (method === 'GET' && url === '/healthz') {
            res.statusCode = 200;
            res.end(JSON.stringify({ ok: true }));
            return;
        }

        const sessionMatch = url.match(/^\/api\/session\/([^/?]+)$/);
        if (method === 'GET' && sessionMatch) {
            const id = sessionMatch[1];
            if (id.endsWith('_gone')) {
                res.statusCode = 404;
                res.end(JSON.stringify({ _tag: 'SessionNotFoundError', message: 'Session not found' }));
            } else if (id.endsWith('_archived')) {
                res.statusCode = 200;
                res.end(JSON.stringify({ data: { id, time: { created: 1700000000000, archived: 1700000009000 } } }));
            } else {
                const session = sessions.get(id);
                if (!session) {
                    res.statusCode = 404;
                    res.end(JSON.stringify({ _tag: 'SessionNotFoundError', message: 'Session not found' }));
                } else {
                    res.statusCode = 200;
                    res.end(JSON.stringify(sessionResponse(id, session)));
                }
            }
            return;
        }

        if (method === 'POST' && url === '/api/session') {
            // Create (owning agent) or spawn (child session — the adapter's
            // spawn_sub_agent posts parentID + the kanbyte.thinking metadata).
            sessionCounter += 1;
            const id = `ses_ff_${sessionCounter}`;
            const thinking = body.metadata?.['kanbyte.thinking'] ?? null;
            sessions.set(id, {
                title: body.title ?? '',
                parentID: body.parentID ?? null,
                thinking,
                model: body.model ?? null,
                archived: false,
            });
            record({
                event: 'create',
                id,
                title: body.title ?? '',
                parentID: body.parentID ?? null,
                thinking,
                model: body.model ?? null,
            });
            res.statusCode = 200;
            res.end(JSON.stringify({ data: { id } }));
            return;
        }

        if (sessionMatch && method === 'PATCH') {
            const id = sessionMatch[1];
            const session = sessions.get(id);
            if (!session) {
                res.statusCode = 404;
                res.end(JSON.stringify({ _tag: 'SessionNotFoundError', message: 'Session not found' }));
                return;
            }
            if (body.archived === true) {
                session.archived = true;
                record({ event: 'archive', id });
            } else if (typeof body.title === 'string') {
                session.title = body.title;
                record({ event: 'rename', id, title: body.title });
            }
            // The adapter's rename/archive expect 204, empty body.
            res.statusCode = 204;
            res.end();
            return;
        }

        if (method === 'POST' && /^\/api\/session\/[^/]+\/prompt$/.test(url)) {
            const id = url.match(/^\/api\/session\/([^/]+)\/prompt$/)[1];
            const text = typeof body.text === 'string' ? body.text : '';
            record({ event: 'prompt', id, chars: text.length, marker: promptMarker(text) });
            res.statusCode = 200;
            res.end(JSON.stringify({ ok: true }));
            return;
        }

        res.statusCode = 404;
        res.end(JSON.stringify({ _tag: 'NotFound' }));
    });
});

server.listen(shimPort, '127.0.0.1', () => {
    console.log(`opencode-shim (full-flow): listening on 127.0.0.1:${shimPort}, recording to ${logPath}`);
});

// Self-exit when the app under test dies (the lifetime contract above).
const BOOT_GRACE_MS = 10_000;
const POLL_MS = 2_000;
const FAILURES_BEFORE_EXIT = 3;
const startedAt = Date.now();
let failures = 0;

setInterval(async () => {
    if (Date.now() - startedAt < BOOT_GRACE_MS) {
        return;
    }
    try {
        const response = await fetch(`http://127.0.0.1:${appPort}/up`, { signal: AbortSignal.timeout(1_500) });
        failures = response.ok ? 0 : failures + 1;
    } catch {
        failures += 1;
    }
    if (failures >= FAILURES_BEFORE_EXIT) {
        console.log('opencode-shim: the app under test is gone — exiting');
        process.exit(0);
    }
}, POLL_MS);

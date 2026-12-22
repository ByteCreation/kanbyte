#!/usr/bin/env node
// STATELESS OpenCode shim for the Playwright suite (add-session-recovery).
//
// WHY THIS EXISTS: the recovery legs (reconnect/restart) drive the real
// OpenCode adapter — but the developer's `.env` points OPENCODE_API_URL at the
// REAL local server, and the isolation contract forbids the suite from
// touching it (no real sessions, no strays). webserver.sh boots this shim and
// points the app at it. R4 ("no mocked backend") is preserved: the app under
// test is still the real binary with real SQLite, real services, real
// endpoints — the shim stands in for the EXTERNAL OpenCode server (no existing
// spec reaches it; live spawn is off), exactly like the Rust suite's shim
// (tests/session_recovery/support.rs — the SAME rules, kept in sync by hand:
// this module is the e2e leg's copy).
//
// Rules (rule-based on the session id — no shared state, restart-safe):
//
//   GET  /api/session/{id}      id ending `_gone` → 404 (missing); id ending
//                               `_archived` → 200 carrying a `time.archived`
//                               stamp (unavailable); otherwise → 200 live.
//   POST /api/session           → 200 {"data": {"id": "ses_e2e_new"}} — the
//                               SAME deterministic id every time.
//   POST /api/session/{id}/prompt → 200 (the prompt is accepted).
//   anything else               → 404.
//
// Auth is ignored (the adapter sends basic auth; the shim does not care).
//
// LIFETIME: webserver.sh `exec`s the app (no trap can reach this child), so
// the shim self-exits when the app dies: it polls the app's /up health
// endpoint and exits after three consecutive failures (past a boot grace).
//
// Usage: node e2e/opencode-shim.mjs <shim-port> <app-port>

import { createServer } from 'node:http';

const shimPort = Number(process.argv[2]);
const appPort = Number(process.argv[3]);

if (!shimPort || !appPort) {
    console.error('opencode-shim: usage: node e2e/opencode-shim.mjs <shim-port> <app-port>');
    process.exit(1);
}

const server = createServer((req, res) => {
    const url = req.url ?? '';
    // Drain the body (the adapter sends one for create/prompt; unused).
    req.on('data', () => {});
    req.on('end', () => {
        res.setHeader('content-type', 'application/json');
        const method = req.method;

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
                res.statusCode = 200;
                res.end(JSON.stringify({ data: { id, time: { created: 1700000000000 } } }));
            }
            return;
        }
        if (method === 'POST' && url === '/api/session') {
            // The deterministic create answer (the parity legs rely on it).
            res.statusCode = 200;
            res.end(JSON.stringify({ data: { id: 'ses_e2e_new' } }));
            return;
        }
        if (method === 'POST' && /^\/api\/session\/[^/]+\/prompt$/.test(url)) {
            res.statusCode = 200;
            res.end(JSON.stringify({ ok: true }));
            return;
        }
        res.statusCode = 404;
        res.end(JSON.stringify({ _tag: 'NotFound' }));
    });
});

server.listen(shimPort, '127.0.0.1', () => {
    console.log(`opencode-shim: listening on 127.0.0.1:${shimPort}`);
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

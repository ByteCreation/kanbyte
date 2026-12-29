import { defineConfig } from '@playwright/test';

// Phase G4 (build plan 7.4 + task 5.4's UI-path leg): the Playwright suite
// drives the app AS SERVED — no mocked backend (platform-and-testing R4).
//
// webServer design (documented in docs/click-through-checklist.md, G4 section):
//
// - The app is served by the PRE-BUILT ./target/debug/kanbyte binary (e2e/
//   webserver.sh), NOT `cargo run`: a parallel build may hold the cargo target
//   lock and the suite must never block on it. One-time build step when the
//   binary or the frontend assets are missing: `cargo build` / `npm run build`
//   (webserver.sh fails fast with that instruction).
// - THROWAWAY database: a fresh DATABASE_URL on a dedicated test port (8899 by
//   default — avoids the dev 8000 and the container 8080), deleted + migrated
//   on every boot (`serve` does NOT auto-migrate; webserver.sh runs
//   `migrate --force` first).
// - The nginx-front leg is DEFERRED to H1 (docker is down on this host —
//   adjudicated G4 scope note): the suite runs against the binary-served app.
//   "No mocked backend" is preserved either way — real SQLite, real services,
//   real endpoints.
//
// Determinism (plan §3): ONE worker, no fully-parallel — the suite shares one
// database, mints global references, and rides the SSE reload debounce.
// Retries stay at 0: Playwright retries cannot distinguish infra failures
// from assertion failures, so assertion failures are never retried away
// (infra flakes re-run the suite).
const PORT = Number(process.env['E2E_PORT'] ?? 8899);
const BASE_URL = process.env['E2E_BASE_URL'] ?? `http://127.0.0.1:${PORT}`;
const DB_FILE = process.env['E2E_DB_FILE'] ?? 'storage/app/e2e.sqlite';

// Structural spawn guard (test infra): the suite runs with live spawn OFF by
// default, so no test can ever spawn a real agent as a side effect (live agents
// mutate kanbyte state and consume GPU). An explicit KANBYTE_LIVE_SPAWN=true in
// the caller's environment still opts IN (owner-triggered LIVE smoke runs) —
// the file tier keeps that mechanism: the env key seeds kanbyte.env at the
// first load (add-file-driven-config D4), and the registry default is false
// anyway (the guard's value coincides with the default; the OPT-IN path is
// what matters — it rides the migration, never a retired tier).
process.env['KANBYTE_LIVE_SPAWN'] ??= 'false';

// The settings file tier (add-file-driven-config D2/D4): the scratch
// kanbyte.env both the webserver (KANBYTE_ENV) and the wizard spec
// (e2e/setup.spec.ts — it deletes + rebuilds the file mid-suite) need.
// storage/app/ is gitignored; webserver.sh deletes it on every boot (CI always
// starts fresh — the first request seeds it from the boot's env keys, the
// hermetic overrides + the essential config project_dir — enforce-config-
// dependencies).
process.env['E2E_KANBYTE_ENV'] ??= 'storage/app/e2e-kanbyte.env';

export default defineConfig({
    testDir: './e2e',
    fullyParallel: false,
    workers: 1,
    retries: 0,
    reporter: [['list']],
    timeout: 60_000,
    use: {
        baseURL: BASE_URL,
        trace: 'on-first-retry',
    },
    webServer: {
        command: 'bash e2e/webserver.sh',
        url: `${BASE_URL}/up`,
        // Dev convenience: reuse a server already listening on the port. The
        // suite tolerates accumulated state (unique fixture titles/tags); CI
        // always boots a fresh throwaway database.
        reuseExistingServer: !process.env['CI'],
        timeout: 120_000,
        env: {
            E2E_PORT: String(PORT),
            E2E_DB_FILE: DB_FILE,
            E2E_KANBYTE_ENV: process.env['E2E_KANBYTE_ENV'],
            // The app reads DATABASE_URL from the process environment (it
            // wins over .env); APP_URL must match the incoming Host header.
            DATABASE_URL:
                process.env['E2E_DATABASE_URL'] ?? `sqlite://${DB_FILE}?mode=rwc&journal_mode=wal&synchronous=normal`,
            APP_URL: BASE_URL,
        },
    },
});

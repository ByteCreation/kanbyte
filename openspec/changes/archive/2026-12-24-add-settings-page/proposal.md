# Proposal

## Why

kanbyte's configuration is scattered across three places with no single home:

- **Client prefs**: the theme lives in `localStorage` + a blocking head script (add-theme-toggle) — invisible to agents, unrecorded in the event log, and different per browser.
- **Runtime/env config**: `KANBYTE_LIVE_SPAWN`, `OPENCODE_MODEL`, `OPENCODE_API_URL`, `HERDR_BIN`, `HEARTBEAT_TIMEOUT_SECONDS`, `STALL_TIMEOUT_SECONDS`, `KANBYTE_HIGH_THINKING`, `KANBYTE_API_BASE` (add-kanbyte-foundation task 1.5; add-live-agent-spawn) — all env-driven at boot, so changing any of them means editing `.env`/compose and restarting the container.
- **No surface at all**: gap G4 — the card's assigned avatar has no agent-identity read/config source (GLOSSARY "Assigned avatar (gap G4 fallback)"; click-through-checklist row 10).

The user asked for one configuration page where these things can be set. Parity is non-negotiable ("one state, two doors"): whatever the page writes must be writable (and readable, and auditable) through the SAME endpoints an Overseer/agent uses.

## What Changes

- **New capability `settings`**: a server-side settings store (SQLite table on the portable volume) with a resolution order **db override → env value → built-in default**; env stays the floor, the portability contract, and the ONLY home of secrets.
- **Settings page** (`/settings`, gear affordance in the board header): grouped items, each showing its effective value, its source (db/env/default), its type/validation, and how it takes effect; secrets render masked with an "edit via env" note.
- **Parity API**: `GET /api/settings` (list with effective value + source), `PUT /api/settings/{key}` (set override), `DELETE /api/settings/{key}` (clear override) — new scopes `settings:read` / `settings:write` in the scoped-token vocabulary; no bearer token ⇒ `human-UI` with every scope, so the UI path is the parity path.
- **Audit**: every set/clear appends a `config_changed` event (actor = request channel) to the append-only event log — settings history is as durable as every other kanbyte state change.
- **Theme moves server-side**: the theme becomes a settings key (`theme`: light|dark, unset = follow OS); the FOUC-safe head script reads the server-rendered value instead of localStorage. The existing header toggle keeps working, now writing through the settings endpoint. This removes the last client-only state and gives the theme parity + audit.
- **Items covered**: theme; live-spawn gate; model pinning; OpenCode endpoint (non-secret parts); herdr binary path; heartbeat/stall timeouts; high-thinking flag; KanByte API base. **Excluded (documented)**: deployment-level values (bind/port, `KANBYTE_APP_URL`, `KANBYTE_APP_KEY`, `NGINX_PORT`, `DATABASE_URL`/volume paths) — process-level, restart-required, and env-owned per DEPLOYMENT.md. **Reserved**: the Agents group (gap G4 avatar/assignment source) lands with the G4 change, which first needs an agent-identity data model.
- **Docs**: parity-matrix rows + E-gate coverage update, `AGENT_API.md` section + event-category row, GLOSSARY add-only entries, DEPLOYMENT.md note (env values are UI-overridable at runtime).

Out of scope: secret values (never read, stored, or served — `OPENCODE_PASSWORD` et al stay env-only); deployment-level/restart-required config; per-ticket or per-agent config overrides (global runtime config only); SSE push of settings changes (the page reads on navigation; single-user app); migration of existing localStorage theme values (server value wins; a previously stored browser theme falls back to OS preference — documented).

## Impact

- Affected specs: `settings` (new capability — ADDED requirements only; base specs unpromoted), `board-ui` (ADDED: settings affordance + theme persistence mechanism). Stacked on `add-kanbyte-foundation`, `add-theme-toggle`, `add-live-agent-spawn`.
- Affected code (trait-first): new `src/domain/` settings trait + trait tests; sqlite adapter + migration; application service (resolution, validation registry, events); `src/routes/api.rs` + handlers; scope vocabulary (`src/application/tokens.rs`); `/settings` Inertia page + header affordance; theme module migration; parity matrix + contract tests (cargo API leg + Playwright UI leg); docs. kanbyte contains NO LLM logic — settings only configure how it orchestrates OpenCode sessions.
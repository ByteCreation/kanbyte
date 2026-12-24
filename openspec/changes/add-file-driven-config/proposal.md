# Proposal

## Why

The owner's request (2026-12-23): kanbyte's config becomes **FILE-DRIVEN with first-start onboarding** — add the project directory to config; add a first-start concept that prompts the user to set it, an OpenAI-compatible endpoint, and a check for available models to choose for starting agents, plus anything else needed as min config to start writing a brief; a config file placed in a project to save all of this and all other config — "all config needs to be saved and read from kanbyte.env file which exists in a dir that any project can use — this needs to be considered in a way that works when actually developing kanbyte and also works when kanbyte is used in a project."

**Owner decisions (answered 2026-12-23):**
1. **kanbyte.env = SINGLE SOURCE OF TRUTH** — the Settings UI reads/writes it directly; the db-override layer is RETIRED; the file IS the storage.
2. **Location + git**: in-project = `.kanbyte/kanbyte.env`; active-dev = `kanbyte/kanbyte.env` (app root) — both modes work. Gitignored + a committed `kanbyte.env.example` documents the shape (.env.example discipline).
3. **First start: BOTH** — a web setup wizard AND a CLI setup.
4. **Project directory**: "the directory all agent work defaults output to, anything the agents do will output in that directory, the docroot of whatever kanbyte is set to work on." The OpenCode API IGNORES directory scoping — injection rides the documented steering mechanism (connection header), never the API. This SUBSUMES the deferred spawn-time workspace-injection TODO — resolved here, not double-designed.
5. **Endpoint + model check**: kanbyte gains model DISCOVERY (the OpenCode server's real model-listing surface, verified against live sources); first-start + Settings present available models; the choice saves to kanbyte.env (opencode_model) and is used at spawn.
6. **Cache semantics** (owner supplement): the file is read ONCE then cached; any settings save refreshes the cache (write-through); a "flush config cache" button on the Developer nav re-reads the file (new API surface — declared).

## What Changes

- **kanbyte.env** — a flat `key = value` config file, the single source of truth for settings; CWD-relative discovery (`.kanbyte/` in-project, `kanbyte/` active-dev) + a `KANBYTE_ENV` env override; gitignored + committed example. (RENAMED from the draft's `kanbyte.conf` per the owner, 2026-12-23 — the format decision is unchanged: flat `key = value`, owner-confirmed.) The override var followed: `KANBYTE_CONF` → `KANBYTE_ENV` per the owner, 2026-12-24 — the var now matches the file's name; clean break, no compat alias (only the test infra ever set it; all updated).
- **Settings rework** — resolution becomes kanbyte.env → built-in default (the db-override layer AND the env tier for settings keys are RETIRED; source badges file/default; DELETE removes the file entry); a one-shot first-load migration (db overrides land in kanbyte.env — `theme=db:dark` → `theme=dark` — AND the file is seeded from the process-environment settings keys present at that first load, secrets excluded, so the dev instance's `KANBYTE_LIVE_SPAWN`/`OPENCODE_API_URL`/`OPENCODE_MODEL` survive); secret keys stay env-only, valueless.
- **Config cache** — process-wide read-once cache; write-through on every save (atomic tmp+rename); a flush-cache endpoint + Developer-group button; missing/corrupt degrade leniently (warn, never boot-fail); NO file watcher (read-once + manual flush only).
- **Model discovery** — `GET /api/models`, a server-side proxy of the OpenCode server's listing (queried with the project dir as the location; the password stays env-only server-side — the browser never calls OpenCode directly); graceful degradation; wizard + Settings present the choice.
- **First-start onboarding** — a `/setup` web wizard (auto-redirect on first start, skippable — the board is never hard-gated) AND a `kanbyte:setup` CLI command; the min set = project dir + OpenCode endpoint + model (rationale in design D6); env-secret warnings; `live_spawn` stays OFF.
- **project_dir** — a new registry key (non-empty absolute path); the connection header carries it as the agents' PRODUCTION docroot (steering, never the API); D1's TEST-output isolation is UNCHANGED; resolves the deferred workspace-injection TODO.
- **In-project template trim** — `.kanbyte.env.example` loses the settings keys (the env tier retires); infra + secrets stay.
- **Docs/parity** — AGENT_API.md + parity-matrix.md + parity_matrix_coverage.rs + GLOSSARY (ADD-ONLY) + DEPLOYMENT.md.

## Scope decision

ONE change, not stacked: this feature is one coherent unit — the kanbyte.env file is the foundation the wizard, discovery, and injection all build on, and splitting creates cross-change dependencies + multiple review cycles for one owner request. Precedent: add-in-project-mode landed as one large change (6 requirements); this one carries ~11 requirements across three capability deltas (settings, agent-integration, e2e-flow-suite).

## Impact

- **Specs**: settings (ADDED), agent-integration (ADDED), e2e-flow-suite (ADDED). ZERO MODIFIED/REMOVED — ADDED-only stacking; the db-tier retirement lives in the new deltas + design + commit record as a scope constraint (precedent bc123a1: landed deltas are historical scope constraints, not content pins; never edit landed deltas).
- **Code**: `domain/settings.rs` (registry + sources), `application/settings.rs` (service rework), NEW `infra/conf.rs` (loader + cache), `infra/opencode` (discovery client), `http/handlers/settings.rs` + NEW `models.rs`, routes, NEW `console/setup.rs`, NEW `resources/js/pages/Setup.tsx` + `Settings.tsx` changes, `application/live_spawn.rs` (header injection), `config/.kanbyte.env.example` (trim), docs ×4, tests.
- **API-surface delta — DECLARED** (this is NOT a zero-API-delta change): `GET /api/models`, `POST /api/settings/flush-cache`, settings-endpoint semantics (source `file`/`default`, DELETE = remove entry).
- **Dependencies**: ZERO new crates — the flat parser is hand-rolled (~40 lines + tests; no `toml` in Cargo.lock; JSON would lose comments).
- **Deploy timing**: dev :8000 is RUNNING for the owner's live testing — the rebuild/restart window needs coordination (standing rule: never uncoordinated restarts). The dev first-load migration creates kanbyte.env (theme=dark + the dev env keys seeded) → kanbyte.env exists → no first-start redirect; the e2e suite's config-override mechanisms move to the file tier (per-run scratch kanbyte.env — the e2e-flow-suite delta covers the rework).
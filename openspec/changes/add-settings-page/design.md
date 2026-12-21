# Design

## D1 — server-side settings store with a three-tier resolution order

A `settings` table on the portable SQLite volume (`key` PK, `value`, `updated_by`, `updated_at`) holds **overrides only**. Every consumer resolves a setting as **db override → env value → built-in default**. This keeps three invariants at once:

- **Portability (decision 12 / task 1.5)**: env remains the floor and the only place deploy-specific values live; a fresh clone with no DB overrides behaves exactly as today.
- **Parity**: the page writes the same store an agent writes through the API — one state, two doors.
- **Audit**: the store is small and current-state; the *history* lives in the append-only event log (`config_changed`), matching the foundation's state-plus-event-log pattern.

The store is read per use (no boot caching), so overrides take effect live; the cost is one indexed SQLite lookup per read, negligible at kanbyte's scale.

## D2 — parity endpoints + scope vocabulary extension

Three endpoints, all behind `authenticate_scoped_token` (no bearer ⇒ `human-UI` channel with every scope — gap G5):

- `GET /api/settings` — every configurable item with `{key, group, label, type, validation, value (effective), source: db|env|default, env_default, takes_effect, secret}`. Secret items carry `secret: true` and NO value (see D5).
- `PUT /api/settings/{key}` — body `{value}`; validated per the key's registry; upserts the db override; emits `config_changed`.
- `DELETE /api/settings/{key}` — clears the override (falls back to env/default); emits `config_changed`.

New scopes `settings:read` (GET) and `settings:write` (PUT/DELETE) join the `Scope` vocabulary; `Scope::ALL` grows with them so existing `*` tokens keep working. Unknown key ⇒ 404; invalid value ⇒ 422 with the key's validation rules; a secret key on PUT/DELETE ⇒ 404 (secrets are not configurable through the API at all — D5). No human-only path (api-parity R4).

## D3 — theme becomes a settings key (server-backed, FOUC-safe)

Theme joins the store as `theme` (light|dark; **unset = follow OS**). Resolution for rendering: db override → `prefers-color-scheme` → light. The blocking head script stops reading `localStorage` and reads a server-rendered value (embedded in `app.html`'s head at render time from the settings service) — still pre-paint, still FOUC-safe, now correct for every browser and recorded in the event log. The header toggle stays where it is but writes through `PUT /api/settings/theme` (optimistic DOM flip, then the request; on failure, revert + surface the error). `localStorage['kanbyte-theme']` is no longer read or written; a previously stored choice falls back to OS preference until re-toggled (single-user dev tool — documented, not migrated). add-theme-toggle's requirement text is storage-agnostic ("persists the user's explicit choice"), so this change stacks an ADDED board-ui requirement for the mechanism without contradicting it.

## D4 — per-item take-effect semantics: all live, restart-required config excluded

Every page item is read **per use** by its consumer (Go trigger reads the spawn gate; spawn reads model pinning; adapter calls read endpoint/bin path; the sweep reads timeouts; roster spawn reads high-thinking; connection headers read the API base), so every override takes effect on the next use without a restart. Values that would require a process/container restart — bind address, published ports, `KANBYTE_APP_URL`, `KANBYTE_APP_KEY`, `DATABASE_URL`/volume paths — are **excluded from the page** and stay env-only (DEPLOYMENT.md owns them). This is both a safety boundary (you cannot brick the container's own listener or DB location from inside it) and the reason "takes effect live" is uniform on the page.

## D5 — secrets stay env-only, structurally

The settings registry carries a `secret` flag per key. Secret-backed credentials (`OPENCODE_PASSWORD`, any future API keys) are NEVER read into the store, NEVER served (the GET response omits their values entirely — masked rendering is a UI concern over an absent value), and are NOT writable through PUT/DELETE (404, not 422 — the key is not configurable, period). The page renders them as rows with a lock note: "set via environment; not editable here". N2 secrets hygiene is preserved by construction, not by convention.

## D6 — gap G4 gets a reserved home, not a speculative implementation

The page's group structure (Appearance / Agent runtime / …) is data-driven from the registry, so new groups are additive. The **Agents group is reserved** for the G4 avatar/assignment source but NOT implemented here: avatar resolution needs an agent-identity data model (which agents exist, their names/icons) that kanbyte does not have yet — inventing one inside a settings change would violate trait-first discipline and guess at a model the G4 change owns. This change reserves the namespace (`agent.*` keys) and documents the extension point; G4's own change adds the identity model and fills the group. (Owner-visible pushback logged: building avatar config now would be config-for-a-model-that-does-not-exist.)

## D7 — trait-first layering (decision 13)

Domain: a `SettingsRepository` trait (`get_override`, `set_override`, `clear_override`, `list_overrides`) + a validation-registry type — written with trait tests BEFORE any business logic. Application: `SettingsService` (resolution order, validation dispatch, `config_changed` emission). Infra: the sqlite adapter implements the domain trait only; dependency direction never inverts. No LLM logic anywhere in kanbyte — settings configure orchestration only.

## D8 — the configurable items

| Key | Group | Today | Validation | Takes effect | Notes |
| --- | --- | --- | --- | --- | --- |
| `theme` | Appearance | localStorage + head script (client-only) | `light` \| `dark` (unset = follow OS) | live (immediate re-render) | D3 migration; parity + audit gained |
| `live_spawn` | Agent runtime | env `KANBYTE_LIVE_SPAWN` (default false) | boolean | live (read on Go) | cost gate stays explicit; the page shows current state prominently |
| `opencode_model` | Agent runtime | env `OPENCODE_MODEL` (optional) | non-empty `providerID/modelID` string | live (read at spawn) | unset ⇒ OpenCode server default |
| `opencode_api_url` | Agent runtime | env `OPENCODE_API_URL` | http(s) URL | live (read per call) | NON-secret only; password is env-only (D5) |
| `herdr_bin` | Agent runtime | env `HERDR_BIN` (default `herdr`) | non-empty string | live (read per invocation) | portability: no hardcoded path either way |
| `heartbeat_timeout_seconds` | Agent runtime | env (default 300) | positive integer | live (read per sweep) | |
| `stall_timeout_seconds` | Agent runtime | env (default 600) | positive integer | live (read per sweep) | |
| `high_thinking` | Agent runtime | env `KANBYTE_HIGH_THINKING` (default true) | boolean | live (read at roster spawn) | agent-integration R2 fallback unaffected |
| `kanbyte_api_base` | Agent runtime | env `KANBYTE_API_BASE` | http(s) URL | live (read at spawn, connection header) | |

Excluded: deployment-level values (D4). Reserved: `agent.*` (D6). Secret: `OPENCODE_PASSWORD` and friends (D5).

## D9 — audit event shape

New stored kind `config_changed` (event-category table row): `{key, old_value, new_value, old_source, new_source}` on the canonical wire shape; stage column empty (ticketless system-scoped audit, like `stage_prompt_version_appended`); actor = request channel (`human-UI` / `Overseer-Agent` / `KanByte agent`). Append-only like every event.

## D10 — testing: parity matrix + dual-path, as always

Parity-matrix rows for the three endpoints + the settings affordance/theme control families; the E-gate coverage check (`tests/parity_matrix_coverage.rs`) updated in the same change. Dual-path contract test: cargo API leg (PUT/DELETE via scoped token ⇒ channel actor) vs Playwright UI leg (page controls ⇒ `human-UI`) — identical resulting state (GET snapshot) and identical `config_changed` frame sequences, ONLY the actor differing (the harness's existing normalization rules). Trait tests for the repository before the adapter; unit tests for resolution order + validation registry; feature tests for the endpoints.
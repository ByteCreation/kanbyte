# Tasks

## 1. Domain layer (trait-first — decision 13)

- [ ] 1.1 `src/domain/`: `SettingsRepository` trait (`get_override`, `set_override`, `clear_override`, `list_overrides`) + settings validation-registry type (key → type/validation/secret/group metadata) — BEFORE any business logic
- [ ] 1.2 Trait tests for the repository contract (in-memory fake): set/get round-trip, clear falls back, list shape, unknown-key behavior

## 2. Persistence

- [ ] 2.1 Migration: `settings` table (`key` PK, `value`, `updated_by`, `updated_at`) on the portable SQLite volume
- [ ] 2.2 sqlite adapter implementing the domain trait (adapter implements the trait only — dependency direction never inverts); integration tests against a real test DB

## 3. Application service

- [ ] 3.1 `SettingsService`: resolution order (db → env → default), validation dispatch per registry, `config_changed` emission (actor = request channel), secret keys refused structurally (never read/stored/served — D5)
- [ ] 3.2 Unit tests: resolution order incl. clear-falls-back-to-env; per-key validation (theme enum, booleans, positive-integer seconds, http(s) URLs, non-empty strings); event detail shape
- [ ] 3.3 Rewire existing consumers to SettingsService resolution (db → env → default), read per use — today they read boot-time config (`config.section::<Kanbyte>()` in `src/application/live_spawn.rs`, `src/application/agent_supervisor.rs`, herdr adapter, model pinning): Go spawn gate (`live_spawn`), roster high-thinking (`high_thinking`), model pinning (`opencode_model`), api base connection header (`kanbyte_api_base`), herdr bin invocation (`herdr_bin`), heartbeat/stall sweep timeouts (`heartbeat_timeout_seconds`/`stall_timeout_seconds`). Feature/unit test proving a db override takes effect WITHOUT restart — at minimum: live_spawn flip on Go, and one sweep timeout. Without this, the spec's live-effect requirement is unbuilt by construction

## 4. Parity API

- [ ] 4.1 Scope vocabulary: `SettingsRead` + `SettingsWrite` join `Scope`; `Scope::ALL` grows with them; middleware wiring
- [ ] 4.2 Routes + handlers: `GET /api/settings` (effective value + source + metadata; secrets valueless), `PUT /api/settings/{key}` (404 unknown/secret, 422 invalid), `DELETE /api/settings/{key}`; feature tests for every branch incl. 403 scope refusals
- [ ] 4.3 Event category: `config_changed` registered in the stored-kind mapping (ticketless system-scoped audit)

## 5. Docs + coverage gates (same change as the API change — api-parity R3)

- [ ] 5.1 `docs/parity-matrix.md`: rows for the three endpoints + the settings/theme control families; `tests/parity_matrix_coverage.rs` updated and green
- [ ] 5.2 `docs/AGENT_API.md`: settings section (endpoints, scopes, validation, `config_changed` shape) + event-category table row
- [ ] 5.3 `GLOSSARY.md` add-only entries (settings page, settings override, effective value/source, reserved Agents namespace); `openspec validate add-settings-page --strict` green

## 6. Web UI

- [ ] 6.1 `/settings` Inertia page: grouped items, effective value + source + take-effect display, inline edit via the parity endpoints, secret rows masked with "edit via environment", keyboard-operable
- [ ] 6.2 Board-header Settings affordance (icon button → /settings; aria-label/title)
- [ ] 6.3 Theme migration (D3): head script reads the server-rendered theme (pre-paint, FOUC-safe); `theme.ts` writes through `PUT /api/settings/theme` (optimistic + revert-on-failure); `localStorage['kanbyte-theme']` no longer read/written; add-theme-toggle's scenarios still pass
- [ ] 6.4 `npm run types:check` + `npm run check` clean on owned files

## 7. Dual-path + browser tests

- [ ] 7.1 Cargo contract test: API-path leg — scoped-token PUT/DELETE ⇒ identical GET snapshots + identical `config_changed` frame sequences vs the UI-path rules, ONLY the actor differing (existing harness normalization)
- [ ] 7.2 Playwright UI-leg click-through: set/clear `live_spawn` + theme on the settings page; dual-path assertion shared with 7.1; add to `docs/click-through-checklist.md`

## 8. Close-out

- [ ] 8.1 Done-checklist vs flow diagram: settings page + parity + audit verified; README/config docs updated if user-facing behavior changed (DEPLOYMENT.md note: env values are UI-overridable at runtime); `openspec validate --strict` re-run
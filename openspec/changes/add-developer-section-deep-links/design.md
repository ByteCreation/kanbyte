# Design

## Context

See proposal.md — Why. Current state the design builds on:

- The settings nav is data-driven: `Settings.tsx` groups the server-resolved `settings` prop by its `group` field **in prop order**, and prop order = `SettingKey::ALL` order (`SettingsService::all()` iterates `ALL`). A group's nav position is therefore the position of its FIRST item in `ALL`.
- Nav selection is `useState` client state (`active`); items stay server-resolved props (thin client, decision 9).
- `setting_json` (shared by `GET /api/settings` and the page props) carries `group` + `group_description` per item — registry metadata rides the wire automatically.
- The e2e suite asserts three nav sections and routes the `live_spawn` write test through the Agent runtime pane.

## Goals / Non-Goals

**Goals:** a registry-metadata change (Developer group + `live_spawn` move) and a client-side URL-sync change (deep links); zero server-behavior change; zero API surface delta.

**Non-Goals:** no route-segment routing; no filter URL state; no moving other keys; no shell redesign; no reserved key namespace for Developer.

## D1 — Developer group: metadata + ordering mechanism

- `SettingKey::group()` returns `"Developer"` for `LiveSpawn`; every other key's group is unchanged.
- **Ordering:** to render Developer as the LAST nav section, move `LiveSpawn` to the END of `SettingKey::ALL` (after `AgentDefaultAssigned`, the Agents group's only item). The remaining keys keep their relative order. The page-prop / `GET /api/settings` LIST order changes (`live_spawn` last). The ONE order-dependent consumer is `tests/settings_page.rs::the_settings_page_renders_every_registry_item_resolved`, which asserts POSITIONAL indices (`settings.9` = `opencode_password`, `settings.10` = `agent.default_assigned`) — this change updates those assertions (secret → 8, Agents item → 9) and adds the regression pin (`settings.10` = `live_spawn` / `Developer`; task 1.2). Everything else is order-independent (reviewer-verified): `api_settings.rs` reads per-key via `.find()`; `settings_store.rs`'s ordering is store-side key-sort (unaffected by a registry move); the e2e specs + full-flow harness Leg B iterate explicit key lists.
- **Why last (not second):** the existing three sections keep their positions — Appearance stays the default-on-arrival section (e2e + user muscle memory unchanged), and dev-facing settings read naturally as the most specialized, final section. The alternative (Developer second, keeping `LiveSpawn` at its current `ALL` position) would insert Developer between Appearance and Agent runtime, reordering the familiar nav (the runtime items themselves stay contiguous) — rejected on the reorder point alone.
- **Helper text** (the existing unit test `every_registry_group_carries_a_pane_description` REQUIRES a description for every registry group — Developer must carry one; `group_description` keeps returning `None` for unknown groups, graceful):

  Exact strings (pinned here; the builder uses them verbatim):
  - `"Developer"` → `"Developer-facing settings — kanbyte's own development and supervision switches, starting with the Go-trigger live-spawn cost gate. Every value takes effect live."`
  - `"Agent runtime"` (updated — drops the stale `"spawn gates, "` phrase, the gate it named moved out): `"How kanbyte reaches the agent runtime — model pins, endpoints, and the stall sweep's timing. Every value takes effect live."`

## D2 — `live_spawn` is the only item moving; Developer is the extension home

Only `live_spawn` moves (the owner's ask). The group ships as the designated home for future developer-facing keys: a future key joins by mapping to `"Developer"` in `group()` — data-driven, no shell change (the same additive pattern the Agents group used in add-agent-registry). NO reserved key namespace (unlike `agent.*`): the group is pure metadata, so any future dev-facing key — whatever its name — can map to it without a parse-guard reservation.

## D3 — URL mechanism: query parameter `section`

- **Parameter + values:** `?section=<slug>`; the slug is the group's EXISTING testid slug (`slug()` in `Settings.tsx`: lowercase, whitespace → hyphen): `appearance` / `agent-runtime` / `agents` / `developer`. Exact, case-sensitive match against the registry's group slugs.
- **Read on mount:** the page initializes `active` from `new URLSearchParams(window.location.search).get('section')` — a matching slug activates that group; missing/unknown (including uppercase or a renamed group) falls back to the default first group, no error. The app is CSR for this route (no SSR hydration path for `/settings`), so a client-side read is sound.
- **No mount-time write:** arrival WITHOUT the param leaves the URL un-rewritten — the URL gains `section` only on the first nav click (the page never rewrites the URL on load, so a clean `/settings` visit stays clean).
- **Nav click:** `setActive(group)` + `window.history.replaceState(null, '', <url with the updated section param>)` — other query params preserved. **Replace, not push:** section selection is ephemeral client state, not navigation history; manual `pushState` entries outside Inertia's visit bookkeeping risk confusing Inertia's popstate handling; the owner's requirement is URL landing, not in-page back/forward through sections. The URL always reflects the current selection (including the default section after a click).
- **Survives saves:** `router.reload()` preserves the current URL (query included), so a deep-linked section survives the post-save reload; the existing client-state preservation also keeps the pane open — consistent either way.
- **Server:** the handler never reads the parameter — `/settings` behaves identically with or without it; no route/handler/endpoint change. Thin client preserved: items are server-resolved props; selection (and its URL reflection) is the only client/route state.
- **Filter:** stays out of the URL (ephemeral client state; out of scope per the proposal's pushback).

## D4 — Alternatives considered (rejected)

- **Route segment** (`/settings/developer`): needs a route + handler parameter + unknown-segment semantics (404/redirect) — server surface for a purely client concern; rejected (proposal pushback).
- **Hash fragment** (`#developer`): fragments conventionally mark in-page anchors, not view state; rejected — the query parameter is the standard for shareable view state and is trivially testable (`toHaveURL`).
- **Server-driven selection** (handler reads/validates `section` and props the active group): unnecessary server logic; the client reads the param and falls back gracefully. Rejected for thin-client purity.

## D5 — No API surface delta (verified)

`setting_json` carries `group` + `group_description` per item, so the move + the new/updated descriptions ride `GET /api/settings` (and the PUT/DELETE replies) automatically — confirmed by reading the serializer + handler. No new endpoint/scope/event; `tests/parity_matrix_coverage.rs` covers API routes only — unchanged; `docs/parity-matrix.md`'s settings row mapping stays valid (its "section nav from the registry groups" control wording remains true); `docs/AGENT_API.md` unchanged (its registry paragraph lists keys but does not group `live_spawn`).

## D6 — a11y + keyboard unchanged

Nav items stay real buttons with `aria-current` on the active section + focus-visible states; the URL sync adds no controls. Drafts/Save/Cancel/filter untouched.

## D7 — E2e impact (builder guidance)

`e2e/settings.spec.ts` updates: the shell test's nav assertions gain the fourth section (`settings-nav-developer`, last); the "all eleven registry items" loop moves `live_spawn` out of the runtime pane's key list (runtime now carries eight; the secret row stays last there) into a developer-pane check; the `live_spawn` write test navigates via `settings-nav-developer`; any other assertion routing `live_spawn` through the Agent runtime pane is re-pointed (the builder greps for them). **Named explicitly (reviewer finding B): `every enterable key saves through its pane and resolves` (~lines 310–439)** — the coverage counterpart for ALL TEN enterable keys and the most involved re-point: its `live_spawn` leg currently runs inside the runtime pane (nav click, row-visible check, the "Live spawn value" select, the badge loop, `putCount === 8`, header comment "the eight"); after the move the runtime leg carries SEVEN enterable keys (`putCount === 7`) and a NEW Developer-pane leg drives `live_spawn` (`putCount === 1`); the final resolved-state loop + cleanup are key-driven (unchanged). The ten-enterable invariant is the guard — dropping the leg instead of re-pointing it would shrink coverage with NO assertion failure. New deep-link tests: `goto('/settings?section=developer')` → Developer active + nav marked; nav click updates the URL `section` param (no reload); unknown slug (`?section=nope`) → default Appearance active, no error. The filter test's page-level count assertions stay valid (the group move does not change filter semantics — verify). Spawn-off guard untouched; strays 0/0 before AND after.
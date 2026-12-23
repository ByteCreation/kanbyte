# Proposal

## Why

Two gaps in the settings page's section nav (the redesign-settings-page shell), both owner-requested:

1. **`live_spawn` sits in the wrong section.** The live-spawn gate is a Go-trigger cost switch for kanbyte's own development and supervision — a developer-facing control, not day-to-day runtime tuning like the model pins, endpoints, and stall-sweep timing that share its "Agent runtime" pane. The owner wants a dedicated **"Developer"** section housing developer-facing settings, with `live_spawn` moved into it.
2. **The selected section is not addressable.** Nav selection is pure client state (the "Settings shell" glossary entry) — a user cannot land on a particular section via the address-bar URL, bookmark it, or share a link that opens it. The owner wants the URL to reflect the currently selected section so sections are deep-linkable.

## What Changes

- **Developer settings group** (registry metadata, data-driven per add-settings-page D6):
  - The settings registry gains a **"Developer"** group; `live_spawn` moves into it (the only item moving today).
  - The Developer section renders as the **last** nav section (after Agents), preserving the existing sections' relative order — Appearance stays the default-on-arrival section.
  - The Developer pane carries its own helper text (registry `group_description` metadata); the Agent runtime helper text is updated to drop the now-stale "spawn gates" phrase (the gate it named moved out).
  - **Developer is the designated home for future developer-facing settings**: future keys join the group through registry `group()` metadata alone — the nav is data-driven, so no shell change is ever needed for a new item (the same additive extension point the Agents group used).
- **URL-addressable sections (deep links)**: the selected section is reflected in the URL as the query parameter `?section=<slug>`, where the slug is the group's existing testid slug (lowercase, spaces → hyphens: `appearance` / `agent-runtime` / `agents` / `developer`).
  - Landing on `/settings?section=<slug>` with a slug matching a registry group activates that section; an unknown or missing `section` falls back to the default first section without error.
  - Selecting a nav item updates the URL client-side (history **replace** — no history entries, no server round-trip); the URL always reflects the current selection.
  - The selection survives saves: `router.reload()` preserves the URL (and the existing client-state preservation keeps the pane open across the post-save reload).
  - **The server ignores the parameter entirely** — the thin-client pattern is preserved: items stay server-resolved props; selection (and its URL reflection) is the only client/route state. No new route, handler, endpoint, scope, or event.
- **No API surface delta**: the group move rides the existing `GET /api/settings` response automatically (`group` + `group_description` are per-item fields on the shared `setting_json` serializer); the parity matrix's settings row mapping (endpoints/scopes/events) stays valid; `parity_matrix_coverage.rs` and `AGENT_API.md` are unchanged (verified — the registry paragraph there does not group `live_spawn`).

## Pushback (out of scope, with reasons)

- **Route-segment routing** (`/settings/developer`): rejected — it would add a web route, a handler parameter, and unknown-segment semantics (404 or redirect): server surface for a purely client-side concern. The thin-client pattern keeps selection client-side; a query parameter achieves the same deep-linking with zero server changes.
- **Hash fragment** (`#developer`): rejected — fragments conventionally mark in-page anchors, not view state; a query parameter is the standard mechanism for shareable view state and is trivially testable (`toHaveURL`). (Both avoid a server round-trip; the query parameter wins on convention.)
- **URL state for the settings-local filter**: out of scope — the filter stays ephemeral client state; this change covers the section only.
- **Server-side section validation / SSR**: none — the page is a CSR Inertia app; the client reads the parameter on mount and falls back gracefully for unknown values.
- **Moving other items into Developer** (e.g. `high_thinking`): only `live_spawn` moves, per the owner's ask; the group ships as the extension home for future dev-facing keys.

## Impact

- Affected specs: `settings` (ADDED requirements: the Developer section + URL-addressable sections; ADDED-only stacking — no base-spec promotion, archive untouched).
- Affected code: `src/domain/settings.rs` (registry metadata: `group()`, `group_description()`, `SettingKey::ALL` order), `tests/settings_page.rs` (positional index-assertion update for the new `ALL` order + the regression pin — reviewer finding A), `resources/js/pages/Settings.tsx` (URL sync), `e2e/settings.spec.ts` (nav/pane assertions for four sections, the `live_spawn` write test's navigation, new deep-link coverage), `GLOSSARY.md` (add-only entries: the Developer settings group + the section deep link), root `README.md` (the human-path bullet's pane list gains Developer).
- Verified unchanged: `kanbyte/docs/AGENT_API.md`, `kanbyte/docs/parity-matrix.md` (endpoint/scopes/events mapping), `tests/parity_matrix_coverage.rs`, the settings route/handler (the server ignores `?section=`), `docs/click-through-checklist.md` row 29 (its "one item per registry group, registry order, data-driven" wording stays true — the builder re-checks and rewords only if it goes stale).
- Additive commits only; kanbyte contains NO LLM logic.
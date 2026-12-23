# Design

## Context

See proposal.md — Why. **Stacking note:** this change builds on the landed `add-developer-section-deep-links` (`bd0e14a`) — that change added URL-sync logic to the Settings component body but left the `SettingDraft` row structure untouched (verified against the landed tree: rows still `flex flex-col` with the meta-line take-effect `ml-auto` + the secret's "Set via environment" note). This change's region is the rows themselves. Current state: the `SettingDraft` component (resources/js/pages/Settings.tsx) renders a vertical stack — line 1: label + key code + source badge + secret badge + take-effect (`ml-auto`); line 2: the control (select/text input) + Clear override (source=db only), or the secret's "Set via environment" paragraph; line 3: validation + built-in default. The registry (`src/domain/settings.rs`) carries label/group/group_description/validation/takes_effect/env_default — NO per-item description. `setting_json` (shared by `GET /api/settings`, PUT/DELETE replies, and the page prop) serializes 11 fields; `SettingResource` (resources/js/types/settings.ts) mirrors them. The e2e suite's row anchors are testid/label/badge-title based; only the secret row's "Set via environment" text + zero-controls are row-internal (settings.spec.ts lines 99, 461 + the secret no-controls checks). `tests/api_settings.rs` does per-field lookups (not exact-shape) and already pins `group_description` non-empty for every item — the pattern to mirror. AGENT_API.md's shape enumeration is STALE (missing `group_description` since redesign-settings-page).

## Goals / Non-Goals

**Goals:** the owner's row pattern on every `SettingDraft` row; a per-item description registry metadata riding the existing response; zero information loss; stable e2e anchors.

**Non-Goals:** no switch/toggle widget conversion; no `AgentRow` restyle; no hover tooltips; no new endpoint/scope/event; no draft-then-save model change (Save/Cancel/filter/pane structure untouched).

## D1 — Per-item `description`: new registry metadata (the embraced API delta)

- New `SettingKey::description() -> &'static str` — a concise "what this does" line for EVERY key. A new unit test mirrors `every_registry_group_carries_a_pane_description`: every key in `ALL` carries a non-empty description.
- `setting_json` gains `"description": key.description()` — additive field on `GET /api/settings` + the PUT/DELETE replies (shared serializer); the `settings_page.rs` handler rustdoc shape comment updates with it. `SettingResource` (TS) gains `description: string` (NON-null — the unit test guarantees every key carries one, unlike the nullable `group_description`).
- **Exact strings (pinned here; the builder uses them verbatim — the reviewer green-lights the copy):**
  - `theme`: "The app's color scheme — light or dark. Unset follows your OS preference; the choice applies on the next render."
  - `live_spawn`: "Gates whether Go may spawn real agents — the live-run cost control. Off by default."
  - `opencode_model`: "The model freshly spawned sessions run on — providerID/modelID. Unset falls back to the OpenCode server's own default."
  - `opencode_api_url`: "The OpenCode server's base URL — the endpoint kanbyte drives agent sessions through."
  - `herdr_bin`: "The herdr binary kanbyte uses for agent tabs and ticket workspaces."
  - `heartbeat_timeout_seconds`: "How long a run may stay silent before the supervisor sweep marks it stalled."
  - `stall_timeout_seconds`: "The grace period after a stall before the supervisor recovers the run (nudge, then retry/regenerate)."
  - `high_thinking`: "Whether reviewer sub-agents may run on high thinking — falling back to the best available level, recorded, when unavailable."
  - `kanbyte_api_base`: "The API base embedded in the connection header that spawned agents call kanbyte back through."
  - `opencode_password`: "The OpenCode server password — an env-only secret; never configurable or served through settings."
  - `agent.default_assigned`: "The default assigned agent new tickets fall back to — the pin tier between the ticket's assigned agent and the global opencode_model."
- **Why not zero-API** (proposal has the full rejection rationale): existing text can't carry "what this does"; a client-side map splits the metadata home and is invisible to the agent door (one-state-two-doors). The delta is bounded: additive field, no new endpoint/scope/event, docs updated.

## D2 — The new row layout (exact placement)

```
<li data-testid="settings-row-{key}" ...>            (filter/data-match highlight unchanged)
  LINE 1 (flex row, items-center, gap-2):
    [label font-medium] [key code chip] [source badge] [secret badge if secret]
    ... ml-auto ...
    [control: select | text input] [Clear override (source=db only)]
    — secret rows: NO control on the right (line 3 carries the env note)
  LINE 2 (description, left-aligned, text-sm muted):
    {setting.description}                            (the new registry metadata)
  LINE 3 (metadata line, left-aligned, text-xs muted):
    {validation} · built-in default: {env_default} (when present) · {takes_effect}
    — secret rows: "Set via environment; not editable here · {validation} · {takes_effect}"
</li>
```

- **Nothing is lost**: take-effect MOVES from today's line 1 (`ml-auto`) to line 3; badges stay beside the name (their `title` attributes — e2e's `span[title*="tier"]` anchor — unchanged); the key code stays as a secondary chip (D3); Clear override stays beside the control with its `settings-clear-{key}` testid; control aria-labels (`{label} value`) unchanged; the secret row keeps ZERO controls (its e2e assertion) and the exact "Set via environment" text. The new secret line 3 also DEDUPLICATES the validation text — today it renders TWICE (the secret paragraph at Settings.tsx:184 AND the unconditional metadata paragraph at :224, verified); the new layout carries it once (reviewer recommendation).
- The pane structure (heading + group description + footer Cancel/Save), the filter, the drafts model, and the reload-after-save pattern are UNTOUCHED.

## D3 — Name = label; key code secondary (Q6)

The owner's "config field NAME" = the human label ("Live spawn") — it leads line 1. The key code (`live_spawn`) stays as secondary metadata beside it (small code chip, as today) — agents and the API door read keys; the layout keeps both without privileging either.

## D4 — Scope: `SettingDraft` rows only; `AgentRow` stays (Q4)

"Everything in settings" = every config-item row (`SettingDraft`) across all four sections (Appearance, Agent runtime, Agents, Developer). The agent-REGISTRY table rows (`AgentRow`) are entity management (inline edit/disable/remove + the add form), not config items — they keep their layout. The Agents pane keeps BOTH: its `agent.default_assigned` config row follows the new pattern; the registry table below it does not.

## D5 — "Toggle" = generic control phrasing (Q3)

The owner's "input box, toggle, or whatever it is" reads as "whatever editable control the setting has" — NOT a request to convert boolean settings into switch widgets. Booleans stay true/false SELECTS (draft-then-save consistency; the selects are keyboard/AT-operable today). Escalation path recorded: if the reviewer reads the owner as wanting real switches, the owner decides via the orchestrator — the builder does NOT convert.

## D6 — "Tooltip under" = a visible line (Q5)

The description is a VISIBLE, left-aligned line beneath the name/control row — not a hover tooltip: readable without hover, consistent with the pane's existing group-description pattern, and testable. (The owner's "under that, aligned LEFT" describes placement — the visible line satisfies it.)

## D7 — API delta inventory + test/e2e impact

- **Docs**: `AGENT_API.md`'s settings shape enumeration gains `description` AND the stale `group_description` fix (doc-only; flagged in the proposal). `parity-matrix.md`: NO change (verified — no shape enumeration there; endpoint/scopes/events mapping unchanged). `parity_matrix_coverage.rs`: route-level only — unchanged. Click-through checklist row 29 + README: verify (neither enumerates row internals) — reword only if stale.
- **Cargo tests**: `tests/api_settings.rs` — per-field lookups stay green (additive field); ADD the description-presence leg (mirror the group_description non-empty assertion). `tests/settings_page.rs` — field lookups + `has_count(11)` unaffected (the test file carries NO shape comment — verified); the `settings_page.rs` handler rustdoc's shape enumeration (~line 26) gains `description` (task 1.2). New domain unit test: every key carries a description.
- **E2E**: row anchors stable (testids/labels/badges). Row-internal exposure: the secret row's "Set via environment" text + zero-controls assertions MUST keep passing (D2 preserves both); the builder greps `e2e/settings.spec.ts` for any other row-internal assertion the layout change touches (e.g. a take-effect title/text assertion) and updates it. Optional new assertion: a row renders its description line (e.g. the live_spawn row's description text visible).
- **Glossary (add-only, task 4.x)**: two new entries — **Settings row layout** (the name-left/control-right/description-beneath pattern + metadata placement) + **Setting description** (the per-item registry metadata + its additive wire field). Existing entries untouched.
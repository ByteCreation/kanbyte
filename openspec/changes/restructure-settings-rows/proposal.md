# Proposal

## Why

The owner prescribed a new row pattern for EVERY config item in every settings section: the field **NAME on the LEFT**, the editable **CONTROL on the RIGHT**, and a concise **"what this does" description UNDER that, left-aligned**. Today's rows (`SettingDraft` in `resources/js/pages/Settings.tsx`) are a vertical stack that leads with metadata: line 1 = label + key code + source/secret badges + take-effect (right-aligned); line 2 = the control (+ Clear override); line 3 = validation + built-in default. There is **no per-item description today** — the registry carries group-level `group_description` helper text and per-item label/validation/takes_effect/env_default, but nothing that says what a setting DOES.

## What Changes

- **Row layout restructure (every `SettingDraft` row, every section)** — the row becomes:
  - **Line 1**: the item's human **label on the left** (with the key code + source/secret badges beside it as secondary metadata) … the **editable control on the right** (input/select per the item's type; booleans STAY selects — see the toggle reading below), with the **Clear override** button beside the control while a db override exists.
  - **Line 2 (new)**: a **visible, left-aligned description line** — a concise explanation of what the setting does (the owner's "tooltip under", read as a visible line, NOT a hover tooltip).
  - **Line 3**: the metadata line — validation · built-in default · take-effect (take-effect moves here from today's line 1; nothing is lost).
  - **Secret rows** keep the locked env-only treatment: no control, and the "Set via environment; not editable here" note leads line 3 (the e2e suite asserts that text + zero controls in the secret row).
- **Per-item `description` registry metadata — AN API SURFACE DELTA, embraced explicitly** (see the dedicated section below): a new `SettingKey::description()` carrying a concise "what this does" string for EVERY key, riding the existing `GET /api/settings` response (and the PUT/DELETE replies) as an additive `description` field — the same pattern `group_description` used in redesign-settings-page D2.
- **Scope: `SettingDraft` rows ONLY.** The agent-registry table rows (`AgentRow`: name/role/model/icon + inline edit/disable/remove) are registry MANAGEMENT, not config items — they stay as-is (design D4).
- **Interpretations stated** (owner's phrasing resolved in-spec): "toggle" = generic phrasing for "whatever editable control the setting has" — NO conversion of boolean settings into switch widgets (design D5); "tooltip under" = a visible description line, not a hover tooltip; "config field NAME" = the human label (e.g. "Live spawn") — the key code (`live_spawn`) stays as secondary metadata beside it (design D3).

## API surface delta — embraced, with reasons (UNLIKE add-developer-section-deep-links, which had zero)

The per-item description is NEW registry metadata, and the owner's pattern needs it on EVERY item — existing text cannot carry it: `validation` ("true | false") and `takes_effect` ("live (read on Go)") say how a value validates/propagates, NOT what the setting DOES; there is no per-item prose to reuse. Two zero-API approaches were considered and rejected:

- **Client-side description map in `Settings.tsx`**: rejected — it splits the metadata home (label/validation/takes_effect/group_description all live server-side in the registry), and the descriptions would be INVISIBLE to the agent door (`GET /api/settings`) — breaking the one-state-two-doors promise for this text.
- **Reusing existing text**: rejected — fails the owner's actual ask ("a concise explanation of what the config does").

So the change EMbraces the delta, bounded as follows:

- **Additive response field only**: `setting_json` gains `description` (every key carries one — unit-enforced, mirroring the `every_registry_group_carries_a_pane_description` pattern). **NO new endpoint, scope, or event**; the PUT/DELETE replies carry it via the shared serializer.
- **Docs**: `AGENT_API.md`'s settings response-shape enumeration gains `description` — AND the change fixes the enumeration's pre-existing staleness (`group_description` is missing from it since redesign-settings-page; doc-only correction, flagged for the reviewer). `parity-matrix.md` needs NO change (verified: it carries no response-shape enumeration; its endpoint/scopes/events mapping stays valid); `parity_matrix_coverage.rs` is route-level only (reviewer-verified previously) — unchanged.
- The TS wire type (`resources/js/types/settings.ts` `SettingResource`) gains `description: string`; the `settings_page.rs` handler rustdoc shape comment updates with it.

## Pushback (out of scope, with reasons)

- **Switch/toggle widget conversion**: the owner's "input box, toggle, or whatever it is" is generic phrasing for the item's existing editable control — converting every boolean to a switch widget is a larger UX change the task does not clearly ask for; booleans stay true/false selects (draft-then-save consistency). Escalation path: if the reviewer reads the owner as wanting real switches, the owner decides via the orchestrator.
- **Agent registry table rows (`AgentRow`)**: stay as-is — registry management rows, not config items (design D4).
- **Hover tooltips**: rejected — a visible line is readable without hover, matches the pane's existing description pattern, and is testable; the owner's "tooltip under" describes placement (under the name/control), which the visible line satisfies.
- **Row testids / control aria-labels / badge title attributes**: unchanged — the e2e suite's stable anchors (`settings-row-{key}`, `getByLabel('{label} value')`, `span[title*="tier"]`, `settings-clear-{key}`, the secret row's "Set via environment" + zero-controls assertions) all keep working.

## Impact

- Affected specs: `settings` (ADDED: the row-layout requirement + the per-item description metadata requirement; ADDED-only stacking — no promotion/archive).
- Affected code: `src/domain/settings.rs` (new `description()` method + 11 pinned strings + unit test), `src/http/handlers/settings.rs` (`setting_json` field + rustdoc shape), `resources/js/types/settings.ts` (`SettingResource.description`), `resources/js/pages/Settings.tsx` (`SettingDraft` layout; `AgentRow` untouched), `tests/api_settings.rs` + `tests/settings_page.rs` (shape-assertion updates + the description-presence test), `e2e/settings.spec.ts` (row-internal assertions — minimal: the secret-row text/controls assertions must keep passing; the builder greps for the rest).
- Affected docs: `docs/AGENT_API.md` (shape enumeration + `description` + the stale `group_description` fix), root `README.md` (verify — the settings bullet does not enumerate row internals; likely no change), `docs/click-through-checklist.md` row 29 (verify wording — it does not enumerate row internals), `GLOSSARY.md` ADD-ONLY (two new entries: "Settings row layout" + "Setting description").
- Additive commits only; kanbyte contains NO LLM logic.
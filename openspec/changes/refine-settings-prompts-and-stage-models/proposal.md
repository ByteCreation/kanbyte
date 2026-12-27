# Proposal — refine-settings-prompts-and-stage-models

## Why

The owner user-tested the build that landed `refine-settings-ux-and-prompt-variables`
(`1c72178`) on 2026-12-27 and filed five more items as one batch:

1. **"'OpenCode model' needs to be 'Default model'."** — the Agent runtime pane's
   model row is labelled "OpenCode model"; with per-stage models landing (item 2),
   the global `opencode_model` becomes exactly that — the DEFAULT/fallback. The
   label should say so.
2. **"There must be a selector for a model in the 'Stage prompts' settings section
   so the user can select a model to be used per stage. If a model is selected,
   this is used for the agent that is spawned as per that stage."** — a per-stage
   model selector (THE feature): each stage gets a model choice; when selected,
   that model is used for the agents spawned for that stage. The owner's
   precedence wording is ABSOLUTE ("this is used").
3. **"Remember that settings need to be in md files that can be part of any
   software development project as well as in the settings interface."** — the
   persistence PRINCIPLE: settings live in project-committed md files (the
   prompts pattern the owner cites: `<project_dir>/kanbyte/prompts/<stage>.md`,
   committed to ANY project, editable in the settings UI). This grounds WHERE the
   per-stage model persists (design fork F1).
4. **"'Stage prompts' need to be renamed to 'Prompts'."** — the dedicated settings
   section's display name.
5. **"When in [the] settings page, the Live part needs to be visible in its normal
   place."** — the board's LIVE indicator (SSE connection state) belongs in the
   settings header "in its normal place" (the board header's pinned brand → Live
   order). Evidence-backed reading: `git log -S "Live"` on `Settings.tsx` is
   EMPTY — the settings page NEVER had a Live element, so this is an ADD, not a
   restore; the `live_spawn` toggle already has a visible normal place (Developer
   group), so it is not the referent.

## What Changes

One change covering the batch (the items interlock — item 2's selector lives in
the pane item 4 renames, and item 3's persistence principle grounds item 2's
storage):

- **Item 1 — "Default model" label.** Display-only rename of the `opencode_model`
  row's label (`src/domain/settings.rs` `label()`: "OpenCode model" → "Default
  model") + its description line for consistency. The KEY stays `opencode_model`
  (renaming it would break committed `kanbyte.env` files + the D8 discovery
  wiring). No spec/GLOSSARY entry pins the label (verified by sweep) — task-level.
- **Item 2 — per-stage model selector + spawn integration (THE feature).** A model
  selector joins each stage row in the (renamed) Prompts pane: the discovered
  models (reusing the page-level `GET /api/models` fetch) + an UNSET "Use default"
  option (fall-through). The selection persists per the F1 form (design.md),
  rides the prompts parity endpoints (the wire shape gains `model`), and the
  spawn-time model-pin chain GAINS A STAGE TIER: the stage's selected model (if
  any) is the TOP tier, before the assigned-agent pin — per the owner's absolute
  wording. The STAGE is threaded through the three model-resolution sites
  (`build_adapters`, `resolve_model_pin`, `archive_ticket_owning_sessions`;
  Done-close = the Done stage). The agent-pin interaction (a stage model
  overriding an assigned agent's own pin) is flagged for reviewer adjudication.
- **Item 3 — md-file persistence (F1).** The per-stage model persists in the
  project's md files. RECOMMENDED form (F1-A): a YAML `model:` frontmatter key in
  each `<project_dir>/kanbyte/prompts/<stage>.md` — self-contained per stage,
  extends the exact pattern the owner cites, "files" plural, no new route (E-gate
  churn minimized). Alternative (F1-B): a dedicated `<project_dir>/kanbyte/
  settings.md`. F1-C (kanbyte.env keys) is OUT — not md, contradicting the
  owner's explicit form (recorded). **SCOPE DISCIPLINE:** this change is scoped
  to the PER-STAGE-MODEL setting only; a general "all settings → md?" migration
  is NOT in scope (it would contradict the just-landed add-file-driven-config) —
  recorded as an OPEN ITEM for owner confirmation (never unprompted).
- **Item 4 — "Prompts" rename.** The dedicated section's display name: "Stage
  prompts" → "Prompts" (nav item + pane heading). DECISION (flagged for reviewer):
  keep the requirement identifier "Stage prompts settings section" and change the
  DISPLAY label via MODIFIED text (the coordinator's step-5 framing), rather than
  an RENAMED operation — the capability name `stage-prompts` STAYS (renaming a
  capability is a much bigger deal: stacked deltas + promotion order); internal
  testids stay (minimal churn).
- **Item 5 — Live indicator in the settings header.** ADD the board's Live
  indicator (SSE connection state — green dot + "Live" / amber + "Reconnecting…")
  to the settings header immediately after the KanByte brand (the board's pinned
  brand → Live order). The settings page obtains the connection state from the
  live event stream (verify the endpoint tolerates a second concurrent client —
  the stream is a read-only replay). The board header's pinned order + behavior
  must NOT regress. Playwright pin for the indicator's presence.

## Impact

- **Capabilities**: `settings` (2 MODIFIED + 1 ADDED), `stage-prompts` (1 ADDED),
  `agent-integration` (1 MODIFIED).
  - `settings`: MODIFIED "Stage prompts settings section" (Prompts rename +
    per-stage model selector + save-through-bar extension + Restore content-only),
    MODIFIED "Destructive actions require confirmation" (Restore scenario: model
    selection preserved), ADDED "Settings header Live indicator".
  - `stage-prompts`: ADDED "Stage model persistence" (the F1-A frontmatter form —
    ADDED-only per the unpromoted-capability rule).
  - `agent-integration`: MODIFIED "Ticket agent assignment" (the model-pin chain
    gains the stage-model top tier; stacks on CURRENT MAIN — clean).
- **E-GATE — IN SCOPE this time (unlike the refine change).** Persisting +
  reading the per-stage model touches the prompts endpoints' WIRE SHAPE:
  `prompt_json` (shared by `GET /api/prompts`, `GET /api/prompts/{stage}`, the
  PUT/restore responses, AND the settings page prop) gains `model`; the
  `UpdatePrompt` input gains an optional `model`. That is an HTTP surface change →
  `docs/parity-matrix.md` (the Stage-prompts-section row + the four prompts
  endpoint rows) + `docs/AGENT_API.md` (the prompts section) update SAME-CHANGE
  (the STOP-and-add pattern). `tests/parity_matrix_coverage.rs` stays green: NO
  new route (the model rides the existing prompts endpoints), so the route tally
  is unchanged — verified, not assumed. (F1-B with a new endpoint WOULD add a
  route + a matrix row — another point for F1-A.)
- **Unpromoted-capability stacking (resolved — established pattern).** The
  settings MODIFIEDs stack on `refine-settings-ux-and-prompt-variables`' deltas
  (COMMITTED `1c72178` but UNPROMOTED — "Stage prompts settings section" +
  "Destructive actions require confirmation" exist only in that delta). The
  `stage-prompts` delta is ADDED-only (the unpromoted-capability rule). The
  `agent-integration` MODIFIED stacks on current main (clean). `validate
  --all --strict` accepts MODIFIED/ADDED against unpromoted requirements with the
  known INFO note (an archive-time constraint); the STRICT promotion order
  resolves it at archive.
- **Promotion order** (for the coordinator): `redesign-single-ticket-lifecycle` →
  `add-stage-prompt-files` → `refine-settings-ux-and-prompt-variables` → THIS
  change. Never promote unprompted (owner-gated).
- **GLOSSARY**: ADD-only — two entries ("Prompts section" capturing the rename,
  superseding the "Stage prompts section" reference in the "Stage prompt" entry
  per the SUPERSESSION-NOTE precedent; "Stage model" for the per-stage model +
  its precedence). No in-place re-anchors (add-only discipline); "OpenCode model"
  has no entry (verified — nothing to fix).
- **No migrations** (md-file persistence — verify; forward-only convention
  unaffected).
- **OPEN ITEM (owner confirmation required, never unprompted)**: the general
  "settings → md files" principle (item 3) is scoped HERE to the per-stage model
  only. A general migration of all settings off `kanbyte.env` to md would
  contradict add-file-driven-config (`d15332a`) — recorded for owner confirmation.
- **Standing rules held**: planning-only (openspec artifacts + validation; no app
  code/tests/docs outside `openspec/`); NOT committed; no live agents; dev :8000
  (PID 889167, serving `1c72178`) + live_spawn gate untouched; scheduler OFF.
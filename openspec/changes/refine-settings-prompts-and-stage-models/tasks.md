# Tasks — refine-settings-prompts-and-stage-models

Phased; each phase lands with its tests green. Standing rules throughout: no
live agents as a side effect of any test (Playwright spawn-off; hermetic herdr);
strays 0/0 before AND after every run; D1 isolation for any test-generated code
(`~/work/kanbyte-workspaces/<ref>/work/`); the repo is read-only to testing;
forward-only migrations (NONE expected — md-file persistence; verify); `serve`
does NOT auto-migrate. Reviewer adjudications on F1–F5 (design.md) govern the
form choices below — the tasks assume the RECOMMENDED options (F1-A frontmatter,
F2 top tier, F3 content-only Restore, F4 keep-name, F5 own-stream); if the
reviewer rules otherwise, the affected tasks adjust per design.md.

## 1. "Default model" display rename (item 1)

- [ ] 1.1 `src/domain/settings.rs` `label()`: `Self::OpencodeModel => "Default
  model"` (was "OpenCode model"). The KEY stays `opencode_model` (`as_str()`) —
  do NOT rename the key (breaks committed kanbyte.env + D8 wiring). Update
  `description()` for consistency: the global default/fallback below a selected
  stage model (e.g. "The default model stages use when no stage model is selected
  — providerID/modelID. Unset falls back to the OpenCode server's own default.").
- [ ] 1.2 Do NOT touch `src/config/services.rs:85` ("OpenCode models" — the
  high-thinking sense, a different meaning). Sweep for any OTHER "OpenCode model"
  display string (the label site is the single one — verify; the registry is
  data-driven).
- [ ] 1.3 Unit test: the registry's `opencode_model` item's `label()` reads
  "Default model" + the description carries the fallback semantics (the existing
  label/description unit test pattern — every key carries one).

## 2. Per-stage model persistence — F1-A frontmatter (items 2+3)

- [ ] 2.1 `src/application/stage_prompts.rs`: parse a YAML `model:` frontmatter
  key from the project stage file. `ResolvedStagePrompt` gains `model:
  Option<String>` (the frontmatter value; None when absent/blank). `resolve`
  strips the frontmatter — `content` is the BODY only. A minimal, deterministic
  parse (a leading `---` block; the `model:` key) — no heavyweight yaml dep unless
  already present. Stock prompts (no frontmatter) → model None.
- [ ] 2.2 `write_project_prompt` writes content + the frontmatter block (when a
  model is set): `---\nmodel: <providerID/modelID>\n---\n\n<content>`. Unset
  (model None) writes content WITHOUT a frontmatter block (or strips it). The
  pane's model select is a STRUCTURED field (not free-text in the textarea).
- [ ] 2.3 **Restore is CONTENT-ONLY (F3-i)**: `restore_default` writes the stock
  CONTENT but PRESERVES the existing frontmatter (the model selection survives a
  prompt restore). Implement by writing frontmatter(existing model) + stock
  content. (If the reviewer rules F3-ii full wipe, this task changes to the
  current whole-file overwrite + the confirmation MODIFIED drops.)
- [ ] 2.4 Hermetic tests (no live agents): frontmatter model persists + resolves;
  unset (no frontmatter / blank) → model None → fall-through; `resolve` strips
  frontmatter (content is the body); write round-trips content + model; Restore
  preserves the model (content-only) — cargo-side, the `api_prompts` /
  `stage_prompts` test patterns.
- [ ] 2.5 **Delivery strips frontmatter**: `deliver_stage_prompt` delivers the
  CONTENT only (frontmatter never reaches the agent) — composes with the landed
  {ticket_ref} substitution (content-only, then substituted). Hermetic test: a
  project file with frontmatter delivers the body (no frontmatter) + the
  substituted ref.

## 3. The prompts endpoints carry the model — E-gate surface (item 2)

- [ ] 3.1 `src/http/handlers/prompts.rs`: `prompt_json` gains `model` (the
  resolved stage model — from frontmatter, null when unset) → `GET /api/prompts`,
  `GET /api/prompts/{stage}`, the PUT/restore RESPONSES, + the settings
  `stage_prompts` prop all carry it. `UpdatePrompt` input gains optional `model:
  Option<String>` (null/absent = unset/clear). `update` writes content + model;
  the raw-template boundary HOLDS (content = the body, no frontmatter, no
  substitution — the cargo-pinned raw-template test stays green).
- [ ] 3.2 Hermetic tests: GET serves content + model (model null when unset); PUT
  with `{content, model}` writes the frontmatter; PUT with model null/absent
  clears it; the settings prop carries model; the raw-template pin (no
  substitution, no frontmatter in content) is UNCHANGED.
- [ ] 3.3 **E-gate docs SAME-CHANGE (STOP-and-add; refine tasks 7.2 precedent)**:
  update `docs/parity-matrix.md` (the Stage-prompts-section row — now "Prompts" +
  model selector; the four prompts endpoint rows — the wire shape carries model)
  + `docs/AGENT_API.md` (the prompts section — document the `model` field).
  VERIFY `tests/parity_matrix_coverage.rs` stays green: NO new route (the model
  rides the existing prompts endpoints) → the route tally is UNCHANGED. If F1-B
  added a route, add the matrix row + bump the tally (do not proceed without it).

## 4. Spawn-chain stage threading + precedence (item 2)

- [ ] 4.1 Thread the STAGE through the three model-resolution sites:
  `build_adapters` (`live_spawn.rs:378`), `resolve_model_pin` (`live_spawn.rs:671`),
  `archive_ticket_owning_sessions` (`live_spawn.rs:829`). A `stage` parameter on
  each; the spawn path passes the triggered stage; the Done-close archival passes
  the **Done** stage. Map every call site (the green-light / stage-trigger /
  brief / Done-close paths).
- [ ] 4.2 **Precedence (F2 — stage model TOP tier)**: the chain becomes
  `stage's selected model (if any) → assigned agent's pin → agent.default_assigned's
  pin → global opencode_model (Default model) → server default (None)`. The stage
  model is resolved from the stage's persisted model (F1-A frontmatter); when
  Some, it WINS (overrides the assigned-agent pin — the owner's absolute
  precedence); when None, fall through to the existing chain unchanged.
- [ ] 4.3 Hermetic tests (fake driver, no live agents): a selected stage model is
  used for that stage's spawn (overrides the agent pin); unset → the existing
  chain (assigned → default_assigned → global → server); the Done-close archival
  uses the Done stage's model; the front-tier fail-soft behavior is unchanged. The
  parity/chain tests that drive `resolve_model_pin` directly gain the new tier.

## 5. The Prompts pane — model selector + rename (items 2+4)

- [ ] 5.1 **Rename (F4 — keep the requirement identifier, change the DISPLAY
  label)**: `STAGE_PROMPTS_SECTION = 'Prompts'` (`Settings.tsx:751`) + the pane
  heading `<h2>Prompts</h2>` (L887). The nav renders "Prompts" before Developer
  (the Developer-last invariant holds). KEEP the capability name `stage-prompts`
  + the internal testids (`settings-pane-stage-prompts`, `stage-prompts-list` —
  minimal churn). Update the pane helper text if it names the section.
- [ ] 5.2 **The model selector joins each stage row** (`StagePromptRow`): a
  `<select>` with options ["" (Use default / fall-through), ...discovered models]
  — REUSING the page-level `GET /api/models` fetch (shared `ModelDiscovery`
  state — no second fetch; the graceful ladder: degraded → the manual/unset
  option stays, never a dead end). The pick writes `providerID/modelID`; the
  empty value = unset. A NEW draft dimension (`modelDrafts: Record<string, string
  | null>`); a stage is "changed" if its content OR model draft differs.
- [ ] 5.3 **Sticky-bar save extends**: `savePrompts` sends ONE `PUT
  /api/prompts/{stage}` per changed stage with body `{content, model}` (model null
  = unset). NO `config_changed`. Partial failure: the successful saves stand; the
  failed stage toasts + its draft stays. Cancel discards the content + model
  drafts. Reload-after-write + deep-link "selection survives a save" unchanged.
- [ ] 5.4 **Restore stays per-row behind its confirmation (F3-i)**: the dialog
  copy updates — "the prompt CONTENT will be overwritten with stock; your model
  selection is preserved; no in-app undo of the content (the honest git note);
  Cancel." Confirm fires `POST /api/prompts/{stage}/restore-default`; dismiss
  fires nothing. (The DestructiveConfirm contract — dismiss = no call/no event —
  unchanged.)
- [ ] 5.5 Playwright (spawn-off): the nav shows "Prompts" before Developer; each
  stage row carries a model selector (discovered models + "Use default"); the
  selector reflects the persisted model; saving content + model writes both;
  Restore confirms + preserves the model; the variables reference + source badges
  + sticky bar are NOT regressed.

## 6. The Live indicator in the settings header (item 5)

- [ ] 6.1 The settings page obtains the SSE connection state — RECOMMENDED (F5):
  subscribe its OWN event stream via the existing `useEventStream` hook (a second
  SSE client). VERIFY `GET /api/events/stream` tolerates multiple concurrent
  clients + no per-connection side effects (the stream is a read-only replay;
  concurrent EventSources are standard). If multi-client is NOT tolerated, fall
  back to a shared-state mechanism (flag to the coordinator).
- [ ] 6.2 Render the Live indicator in the settings header IMMEDIATELY AFTER the
  KanByte brand (`Settings.tsx:1290`) — the board's brand → Live adjacency: green
  dot + "Live" / amber + "Reconnecting…", the board's title strings, the board's
  classes (the `Board.tsx:119-129` treatment verbatim). The board header's pinned
  order + behavior must NOT regress (the settings indicator is additive).
- [ ] 6.3 Playwright pin (spawn-off): the settings header shows the Live indicator
  after the brand; it reflects the connection state (green "Live" when connected);
  the board header's pinned order is unchanged; the theme toggle + close-x are NOT
  regressed.

## 7. GLOSSARY + E-gate verification (items 2-4)

- [ ] 7.1 GLOSSARY (ADD-only — two entries, NO in-place re-anchors): ADD
  **"Prompts section"** (the rename + the pane contents + the SUPERSESSION NOTE
  superseding the "Stage prompt" entry's "Settings Stage prompts section"
  reference per the L199 precedent) + **"Stage model"** (the per-stage model +
  its top-tier precedence + the F1-A persistence + the discovery reuse). Same-
  change discipline (GLOSSARY add-only).
- [ ] 7.2 E-gate verification: confirm `docs/parity-matrix.md` + `docs/AGENT_API.md`
  were updated SAME-CHANGE (task 3.3) + `tests/parity_matrix_coverage.rs` is
  green (no new route → tally unchanged). If ANY HTTP surface drifted beyond the
  prompts wire shape, STOP and add the parity rows (do not proceed).

## 8. Gates

- [ ] 8.1 `cargo fmt` + `cargo clippy --all-targets` clean; `cargo test --all`
  green (incl. `parity_matrix_coverage` + the new persistence/chain tests).
- [ ] 8.2 `npm run types:check` + `npm run check` + `npm run build` clean (e2e
  serves from `public/build` — build before Playwright).
- [ ] 8.3 Playwright spawn-off green (the new/updated specs + no regression);
  strays 0/0 before AND after (herdr `KB-*` tabs + OpenCode `KB-*` alive sessions).
- [ ] 8.4 `openspec validate --all --strict` green (14 items — 10 main specs + 4
  active changes).
- [ ] 8.5 No live agents spawned; dev :8000 (PID 889167, serving `1c72178`) +
  live_spawn gate untouched during gates; scheduler sweep OFF. Post-landing
  (builder lane, after the coordinator's commit): rebuild + redeploy dev :8000 per
  the standing restart pattern (`pgrep -x kanbyte` → `kill <pid>` → `setsid nohup
  env SERVER_HOST=0.0.0.0 ./target/debug/kanbyte serve`) + verify endpoints 200 +
  `migrate --force` no-op (no new migration).

## Promotion note (for the coordinator)

STRICT promotion order: `redesign-single-ticket-lifecycle` FIRST →
`add-stage-prompt-files` SECOND → `refine-settings-ux-and-prompt-variables` THIRD
→ THIS change FOURTH (its settings MODIFIEDs stack on refine's unpromoted deltas;
the stage-prompts delta is ADDED-only; the agent-integration MODIFIED stacks on
main). Never promote unprompted (owner-gated milestone). OPEN ITEM for owner
confirmation (never unprompted): the general "settings → md?" migration is scoped
HERE to the per-stage model only.
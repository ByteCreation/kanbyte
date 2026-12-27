# Tasks

Project-committed stage prompt files. Order: stock prompts + resolution → console
+ packaging → HTTP surface + parity docs → settings UI → tests → GLOSSARY/docs →
gates. **Implementation starts only after the package is green-lit.**

## 1. Stock prompts + file resolution

- [ ] 1.1 Author the six stock prompt files at `kanbyte/prompts/` (`brief.md`,
  `spec.md`, `tasks.md`, `review.md`, `test.md`, `done.md`), re-written for the
  single-ticket lifecycle per design.md's content guidance (no chain residue —
  no "archive the previous roster keyed to chain stages", no "generate an
  openspec entry", no successor-ticket creation). The spec file follows the
  design's full draft (customization-structure awareness + project-file spec
  authoring).
- [ ] 1.2 Embed the stock files via `include_str!` (a stock-prompts module keyed
  by `Stage`) so every build carries them in both deployment shapes.
- [ ] 1.3 Add the file resolver: for a stage, `<project_dir>/kanbyte/prompts/<stage>.md`
  when present + non-blank → that content (source `project`); else the embedded
  stock (source `default`). Uncached — read per use. `project_dir` unset ⇒ stock.
- [ ] 1.4 Rewire `deliver_stage_prompt` (live_spawn.rs) to resolve via the file
  resolver; drop the `seed_if_empty` self-heal + the 404-unseeded path (stock
  always resolves). `execution_prompt_stage` mapping unchanged.
- [ ] 1.5 Retire the DB path (forward-only): remove `StagePromptStore`, the
  sqlite `stage_prompts` repository + its `mod` exports, and the
  `StagePromptVersionAppended` `EventKind` — **remove the variant** (reviewer-
  verified safe: `event_kind_from_stored` returns `None` for unknown kind strings
  and the History handler serves raw `StoredEvent` rows, so legacy
  `stage_prompt_version_appended` rows keep rendering). The `stage_prompts` table
  + migration STAY (inert rows, no data loss). Update `application/mod.rs` +
  `infra/sqlite/mod.rs`.

## 2. Console + packaging

- [ ] 2.1 Retire `kanbyte:seed-prompts` (`src/console/seed_prompts.rs`); add
  `kanbyte:prompts-init` — materialize the stock files into the project's prompt
  directory (target: the `project_dir` setting or an explicit path argument),
  idempotent (skip existing), `--force` overwrites (restore-to-default).
- [ ] 2.2 Packaging: ship `prompts/` in the payload (`scripts/kanbyte-package.sh`
  + the Dockerfile/install path) so `.kanbyte/app/prompts/` carries the stock
  files (the manual restore source; platform-and-testing delta).

## 3. HTTP surface + parity docs (E-gate)

- [ ] 3.1 Rewrite the prompts handlers (`src/http/handlers/prompts.rs`):
  `index` + `show` return the resolved `content` + `source` (`project`/`default`)
  (drop the DB `version`); remove `versions`.
- [ ] 3.2 Add `prompts::update` (`PUT /api/prompts/{stage}` — write the project
  file, create dir + file as needed; body `{"content": …}`; 422 unknown stage)
  and `prompts::restore_default` (`POST /api/prompts/{stage}/restore-default` —
  write the stock content into the project file).
- [ ] 3.3 Add `Scope::PromptsWrite` (`src/application/tokens.rs`) + the scope's
  API-doc entry; while in the file, refresh the stale `PromptsRead` doc comment
  ("the current version per stage and the version log" → the file-based source).
  Wire the new routes (`src/routes/api.rs`): remove the versions route, add the
  two write routes behind `prompts:write`.
- [ ] 3.4 **E-gate docs (build fails on drift):** update `docs/parity-matrix.md`
  (prompts rows: index/show source badge, versions row REMOVED, the two write
  rows with the Settings-section UI mapping; reverse-coverage table; drop the
  "agent-API-only" note — the resource gains a UI consumer) and
  `docs/AGENT_API.md` (§3.4 rewrite: read/write/restore endpoints, `prompts:write`
  in the scope table, `stage_prompt_version_appended` removed from the event
  table, the `config_changed` cross-reference updated).

## 4. Settings UI

- [ ] 4.1 Add the dedicated **Stage prompts** section to the settings page
  (`resources/js/pages/Settings*`): nav item before Developer (Developer-last
  invariant), pane listing the six stages in flow order — source badge, markdown
  editor, Save (`PUT /api/prompts/{stage}`), Restore default (`POST
  /api/prompts/{stage}/restore-default`) — + helper text naming
  `<project_dir>/kanbyte/prompts/` and the version-control story.
- [ ] 4.2 Extend the settings-page handler (`src/http/handlers/settings_page.rs`)
  to pass the resolved `stage_prompts` props (per-stage content + source) through
  the same service the endpoints use (thin client; no human-only path).

## 5. Tests

- [ ] 5.1 Resolver unit tests: project file overrides stock; blank file ⇒ stock;
  missing dir ⇒ stock; `project_dir` unset ⇒ stock; uncached (an edit is seen on
  the next read).
- [ ] 5.2 Delivery test: `deliver_stage_prompt` delivers the resolved prompt
  (project file when present; stock otherwise); no 404 path.
- [ ] 5.3 Endpoint tests (`tests/api_prompts.rs` rewrite): index/show carry
  source; `PUT` writes the file; `restore-default` writes the stock;
  the versions route is gone (404); `prompts:write` enforcement (403 without).
- [ ] 5.4 Settings-UI test: the section renders before Developer; Save fires the
  PUT + flips the badge; Restore fires the endpoint.
- [ ] 5.5 `kanbyte:prompts-init` test: creates the six files; idempotent on re-run;
  `--force` overwrites.
- [ ] 5.6 Dual-path contract test: a prompt edit via the UI path and via the API
  path yield identical state (parity, actor-only difference). Replace the retired
  `tests/stage_prompt_store.rs`; update `tests/live_spawn.rs` +
  `tests/persistence_roundtrip.rs` + `tests/event_log_service.rs` for the retired
  DB path. **No live agents; strays 0/0.**

## 6. GLOSSARY + docs

- [ ] 6.1 GLOSSARY (in-place per the redesign's owner-approved precedent): re-anchor
  **Stage prompt** (DB/versioned → project-committed file over stock default;
  history via the project's git); **Stage prompt seed** (seeding retired; stock
  ships with the app + `kanbyte:prompts-init`); **Event / event log** (drop
  "prompt version appends"); **Ticketless event** (the version-append example is
  retired — re-anchor on `config_changed`). ADD a clause to the **kanbyte.env**
  entry (currently "Gitignored"): the default install gitignores the vendor
  subtree, but a project MAY commit it via the documented CONTENTS-ignore variant
  (no secrets, D5). ADD `prompts:write` to the scoped-token vocabulary.
- [ ] 6.2 Reconcile `kanbyte/kanbyte.env.example`'s "GITIGNORED" wording to the
  owner's commit intent (no secrets per D5; intended to be committed in user
  projects via the CONTENTS-ignore variant; kanbyte's own dev repo keeps it
  gitignored). Add a DEPLOYMENT.md note on the prompt-file structure
  (`<project>/kanbyte/prompts/`, stock in `.kanbyte/app/prompts/`, restore doors).
- [ ] 6.3 Re-anchor the agent-integration spec's Purpose line (main spec L5:
  "…herdr tab lifecycle, versioned prompts, supervision, and run control") —
  "versioned prompts" → "project-committed stage prompt files" (the REMOVED
  "Versioned stage prompts" leaves the Purpose stale). Per the 868136c
  implementation-time re-anchor precedent.

## 7. Gates

- [ ] 7.1 `cargo test` + `cargo clippy --all-targets` + `cargo fmt`; `npm run
  types:check` + `npm run check`; `npm run build` (frontend changed).
- [ ] 7.2 E-gate: `tests/parity_matrix_coverage.rs` passes (parity docs in sync).
- [ ] 7.3 `openspec validate --all --strict` green; GLOSSARY add-only/in-place
  discipline held; no live agents spawned; dev :8000 untouched; `live_spawn` gate
  NOT flipped; strays 0/0 before/after.
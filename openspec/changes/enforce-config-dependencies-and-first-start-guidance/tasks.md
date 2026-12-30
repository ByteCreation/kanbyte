# Tasks — enforce-config-dependencies-and-first-start-guidance

FULL-STACK — the **E-gate (cargo) APPLIES**. Standing rules: no live agents as a
side effect of any test (Playwright spawn-off); strays 0/0 before AND after every
run; no commits (coder leaves changes uncommitted — the parent reviews, re-runs
gates, commits); GLOSSARY add-only; never promote unprompted.

## 1. Backend — the universal dependency mechanism (src/)

- [x] 1.1 `domain/settings.rs` — add `SettingKey::prerequisites(self) -> &'static
  [SettingKey]` (the declarative registry field; the same accessor pattern as
  group/label/validation/takes_effect). Today every key returns `&[]` (the only
  hard dependency is endpoint→setting — design.md §map); the field is the
  universality hook for current AND future items. A unit test pins the accessor
  exists + returns empty for the current keys (the honest today-state).
- [x] 1.2 The **shared guard** — `ensure_config_prerequisites(&[SettingKey])` (a
  `SettingsService` method or a domain helper): resolves each required key; on any
  UNSET prerequisite → the unified actionable refusal (422 + the structured body:
  `message` "you must set {label} before {dependent} can be saved" + `prerequisite
  {key, label, section}`). CHECK THE FRAMEWORK DOCS (AGENTS.md — never guess the
  laravel-rust API) for how abort/handlers carry a custom 422 body; the mechanism
  is the builder's call, the OBSERVABLE is pinned (422 + message + structured
  fields).
- [x] 1.3 `application/settings.rs::set()` — call the guard with
  `key.prerequisites()` before the write (after `refuse_secret`/`validate`,
  alongside the existing AgentDefaultAssigned membership check). Enforcement is
  automatic for every saved item.
- [x] 1.4 `http/handlers/prompts.rs` — `writable_project_dir()` (:60-67) becomes a
  guard call for `[ProjectDir]` (the hardcoded RAW 422 is REPLACED by the unified
  actionable refusal — design.md decision 2). Both doors (`update` :112,
  `restore_default` :127) inherit it. The message names project_dir (the existing
  e2e toast pin `toContainText('project_dir')` survives).
- [x] 1.5 `http/handlers/tickets.rs::store` (:120-129) — call the guard for
  `[ProjectDir]` BEFORE `create_brief` (the NEW owner rule — "no ticket can be made
  without essential config"; design.md decision 8 + §Essential config). The refusal
  is the unified actionable 422 (message "you must set the project directory before
  tickets can be created" + the link to the Agent runtime section). The fail-soft
  `try_spawn_for_brief` AFTER creation is UNCHANGED (live_spawn owns readiness).
  Update the `first_start.rs:9` comment to the reconciled reading ("the interface
  never forces a route — browsing free; dependent actions gated" — the supersession
  record; design.md §Reconciliation).
- [x] 1.6 Feature tests (cargo — the E-gate): the guard helper (unset → the
  structured refusal; set → Ok); the prompts-door refusal (PUT + restore-default
  with project_dir unset → 422 + the structured body); the TICKET-creation gate
  (POST /api/tickets with project_dir unset → 422 + the structured body, no ticket
  created; set → created); `set()` enforcement (a key with a declared prerequisite
  unset → refusal — test the mechanism via the guard or a test fixture; design.md
  §open items records the honest scope: no settings→settings production pair exists
  today). `cargo test` + `cargo clippy --all-targets` + `cargo fmt` green.

## 2. Frontend — actionable-error UX + sign-posting (resources/js)

- [x] 2.1 `lib/boardActions.ts` — `performActionDetailed` exposes the structured
  prerequisite data (a new return field or a sibling extractor reading
  `body.prerequisite`); `extractErrorMessage`'s top-level `message` read is
  UNCHANGED (the toast + the per-field message keep working).
- [x] 2.2 `pages/Settings.tsx` — the per-field red `SaveStatus` (:161-178) + the
  field-error renderer render the message + a LINK to the prerequisite's config
  (`/settings?section={slug}` — the landed deep link; the slug from the
  prerequisite's section). Applies to the settings rows AND the Prompts section
  (both save dependent config through the same path). The link is a real control
  (button/anchor) with an accessible name; FOCUS_RING + the design-system tokens.
- [x] 2.3 The shared toast channel keeps carrying the message (the existing pin
  settings.spec.ts:1166 `toContainText('project_dir')` survives — verify, no
  rework expected).
- [x] 2.4 **Ticket-creation sign-posting** — the New Brief action (`NewBriefDialog.tsx`
  / the Board's New Brief control) refuses / sign-posts while project_dir is unset:
  disabled-with-reason vs error-on-attempt is the DESIGN's call (the OBSERVABLE is
  pinned: the block + the sign-post — the actionable message + the link — + browsing
  stays free). Design-system tokens + FOCUS_RING + accessible name (a11y).

## 3. Essential-config guidance (resources/js)

- [x] 3.1 `pages/Board.tsx` — the dismissible **quick-essential-setup dialog** on
  load when project_dir is unset (a board prop or a settings read — the builder's
  call): it states project_dir must be set before DEPENDENT ACTIONS can be used
  (the reconciled reading — not a hard gate), offers a DIRECT input (one `PUT
  /api/settings/project_dir` — reuse the settings row's save path or the parity
  endpoint), and a Close affordance (closeable — browsing stays free). Dismissal
  PERSISTS (mechanism the builder's call — localStorage vs a flag; must not re-nag
  on every reload). Design-system tokens + FOCUS_RING + accessible name (a11y).
- [x] 3.2 `pages/Board.tsx` — the **persistent amber "!" header indicator** next to
  the Settings gear (the right-aligned header group, :147-179): show-condition =
  project_dir UNSET (essential config incomplete); click → `/settings?section=
  agent-runtime` (the config that needs filling); treatment = the design-system
  WARNING token (amber — the `bg-warning` family the Live indicator uses), glyph
  "!" (the exact glyph/treatment is the design's call — "a amber ! maybe"); it
  SURVIVES dismissing the dialog + disappears once project_dir is set. ADDITIVE —
  the pinned header order (reorder-board-header) is NOT reordered. Real button
  control + accessible name (a11y) + FOCUS_RING + design-system tokens.
- [x] 3.3 `pages/Setup.tsx` — the wizard copy (:181-183 + the step-1 project_dir
  helper :217-220) states the dependency: project_dir must be set before DEPENDENT
  ACTIONS can be used; the board stays viewable; skip/close remains (configure in
  any order — but dependent actions + saves refuse until set). The min-set
  collection + skip + `setup-project-dir` behaviour are UNCHANGED (copy only).

## 4. E2E (additive legs — spawn-off; strays 0/0 before AND after)

- [x] 4.1 The prompts-door actionable refusal: project_dir unset → a prompts-pane
  save (content edit or restore-default) → the per-field red indicator (or the
  toast) carries the actionable message + the LINK; the link navigates to the
  Agent runtime section. The existing pin (settings.spec.ts:1166 the toast contains
  'project_dir') SURVIVES.
- [x] 4.2 The guidance dialog: project_dir unset → the board load shows the
  quick-essential-setup dialog (copy + direct input); setting project_dir in it
  saves (PUT fires, value lands); closing it leaves the board viewable (browsing
  free — never forces a route) + the dismissal persists.
- [x] 4.3 The wizard copy: /setup renders the "must be set before dependent actions
  can be used" copy (min-set + skip unchanged).
- [x] 4.4 The prerequisite-set lift: set project_dir → the prompts save succeeds
  (no refusal). Spawn-off throughout (no agents; the dialog + indicator are UI-only).
- [x] 4.5 **The ticket-creation gate**: project_dir unset → the New Brief action is
  blocked / sign-posted (the actionable message + the link; the design's call on
  disabled-with-reason vs error-on-attempt); the backend refuses POST /api/tickets
  (422, no ticket created). Set project_dir → ticket creation proceeds. Spawn-off
  (the fail-soft spawn is not exercised — no agents).
- [x] 4.6 **The amber indicator**: project_dir unset → the header shows the amber
  "!" indicator next to the gear; clicking it navigates to `/settings?section=
  agent-runtime`; set project_dir → the indicator disappears. Spawn-off (UI-only).
  **(SUPERSEDED by batch E §6.2 — the click REOPENS the dialog, not navigates;
  the e2e leg updates in §6.5.)**

## 5. GLOSSARY (add-only — three new entries)

- [x] 5.1 Add **Config dependency**: a setting (or a write endpoint / dependent
  action) that declares another config item as a prerequisite; a dependent SAVE or
  ACTION attempted while the prerequisite is unset is blocked (422 / sign-posted)
  with an actionable message + a link to where the prerequisite is set; the
  interface never forces a route (browsing always free; only dependent actions +
  saves block). Declarative (`SettingKey::prerequisites`) — universal, current AND
  future. Generalizes the project_dir→prompts 422; gates ticket creation.
  (enforce-config-dependencies)
- [x] 5.2 Add **Essential config**: the config subset that gates dependent actions —
  TODAY `project_dir` (the docroot). Distinct from the D6 wizard MIN SET (project_dir
  + opencode_api_url + opencode_model — the collection set; endpoint/model gate agent
  readiness, owned by the live_spawn gate). A dependent action declares ITS OWN
  prerequisite(s); no blanket min-set gate. (enforce-config-dependencies)
- [x] 5.3 Add **First-start guidance**: the dismissible quick-essential-setup board
  dialog shown when essential config (project_dir) is unset on a partial-config
  instance (kanbyte.env present) — states the dependency, sets it directly,
  closeable — PLUS the persistent amber "!" header indicator next to Settings (shown
  while essential config is incomplete; click → the config to fill; survives dialog
  dismissal). The board is never hard-gated (guidance + sign-posting, not a gate;
  the reconciled reading — browsing free, dependent actions gated). Covers the shape
  the /setup redirect misses. **(The indicator's "click → the config to fill"
  wording is SUPERSEDED by batch E §6.2 — click reopens the dialog; the GLOSSARY
  entry updates in §6.6.)** (enforce-config-dependencies)

## 6. Batch E — dark-mode test refinements (follow-up build; the base impl landed 309ea74)

Owner's dark-mode testing feedback (batch E) — three refinements to the landed
guidance feature. FRONTEND-LED: npm build + Playwright apply; cargo only if the
settings listing grows an `essential` flag (§6.4). The owner tests in DARK mode —
every batch-E surface is dark-mode correct.

- [x] 6.1 **Dialog title dark-mode legibility** — `EssentialSetupDialog.tsx:127`
  the h2 carries NO text color (dark-on-dark on the `CARD_FLOATING_CLASSES`
  dark:bg-zinc-900 card). Give it an explicit light/dark text color matching the
  sibling-overlay heading convention (ConfirmPopup's `text-zinc-700
  dark:text-zinc-200` family — the exact tokens are the design system's call);
  light mode unchanged.
- [x] 6.2 **"!" indicator reopens the dialog** — `Board.tsx:197` onClick currently
  navigates to `/settings?section=agent-runtime`. Change: clear the persisted
  `kanbyte:essential-setup-dismissed` flag + REOPEN the EssentialSetupDialog
  (mechanism the builder's call — lift the open state to Board / imperative handle
  / reopen-signal prop). Update the indicator's accessible name + title to match
  the reopen action (currently "open the Agent runtime settings"). Closing again
  re-persists the dismissal; a successful save never sets the flag (unchanged).
  The gear → /settings stays (the full-settings route remains reachable).
- [x] 6.3 **Essential-first nav pinning** — `Settings.tsx` nav (:1276-1312): the
  group(s) carrying essential settings (`SettingKey::ESSENTIAL` — Agent runtime
  today) pin to the TOP of the section nav (STRUCTURAL — regardless of set state;
  data-driven so a future essential setting's group leads too); registry order
  preserved among the rest; the Prompts-before-Developer invariant unchanged.
  SCOPE READING (flagged for owner correction): section/GROUP ordering, not
  row-order within a section.
- [x] 6.4 **Amber essential note** — an UNSET essential setting's row carries amber
  (warning-token family — consistent with the "!" indicator + the secret badge)
  text stating it is essential and has to be filled in; clears once set; universal
  (future essential settings inherit — data-driven); dark-mode correct. The
  settings listing exposes which settings are essential (an additive `essential`
  field on the serialized setting — builder's call; if added, the cargo gate
  applies + a feature test).
- [x] 6.5 **Update the landed e2e indicator leg** — `e2e/config-dependencies.
  spec.ts:257-270` asserts click → navigates to `/settings?section=agent-runtime`;
  update to the reopen behavior (click → the dialog reopens after dismissal;
  dismissing again re-persists; set project_dir → the indicator disappears). The
  refusal-LINK legs (:95-101, :223) are UNCHANGED (the refusal still links to the
  section deep link).
- [x] 6.6 **Update this change's GLOSSARY entries** — the "First-start guidance"
  entry's indicator wording ("click → `/settings?section=agent-runtime`") is
  superseded by the reopen; record the Settings prominence (essential-first
  ordering + the amber essential note). These are entries THIS change added
  (unpromoted) — keeping them accurate to the spec (the add-only nuance — editing
  a just-added entry vs a historical one — flagged for the reviewer).
- [x] 6.7 **Batch E e2e legs** (additive; spawn-off; strays 0/0 before AND after):
  the dialog title's dark-mode legibility (dark mode → the title is legible on the
  card); the "!"-reopen + dismissal-clear interaction; the essential-first nav
  ordering; the amber essential note (unset → the note; set → none). Dark-mode
  correctness across every batch-E surface.

## 7. Batch F — the Project group + directory picker + info section (follow-up build; full-stack)

Owner testing feedback (batch F, THREE briefs consolidated): a new "Project"
registry group (project_dir moves there) + a directory-picker icon on the
project_dir input(s) → a CROSS-PLATFORM native OS dialog → populate the input
(populate, NOT auto-save) + a short-and-sweet info section in the Project pane. The
picker mechanism is a SERVER-SIDE native dialog (browser-first is NOT POSSIBLE —
design.md §Batch F). FRONTEND + BACKEND: cargo (the endpoint + the registry move) +
npm build + Playwright (the icon/inputs/info section).

- [x] 7.1 **The "Project" registry group + the project_dir move** —
  `src/domain/settings.rs`: add an explicit `Self::ProjectDir => "Project"` arm to
  `group()` (project_dir moves off the "Agent runtime" default arm); add a
  "Project" entry to `group_description()` (the `every_registry_group_carries_a_
  pane_description` test requires it). The essential-first pinning (data-driven,
  Batch E landed) places the Project group at the TOP of the nav AUTOMATICALLY — no
  new pinning code. "Agent runtime" keeps the remaining default-arm riders (reviewer
  decides whether its pane description needs rewording). **RIPPLE**: the refusal
  section slug becomes "project" — update the e2e refusal-link legs
  (`e2e/config-dependencies.spec.ts:95-101, :223`) ?section=agent-runtime →
  ?section=project; correct any stale "Agent runtime today" wording. Cargo feature
  test: project_dir's group is "Project"; the refusal carries section "project".
- [x] 7.2 **The directory-picker endpoint (CROSS-PLATFORM)** — a focused
  sub-resource handler (per AGENTS.md handler discipline): spawns the platform's
  native dialog utility via a per-OS ladder (LINUX: `zenity --file-selection
  --directory` → `kdialog --getexistingdirectory` → `yad`; MACOS: `osascript
  'choose folder'`; WINDOWS: PowerShell `System.Windows.Forms.FolderBrowserDialog`),
  dispatched via `cfg!`/`std::env::consts::OS` + returns the chosen ABSOLUTE path.
  BLOCKING + a SERVER-SIDE timeout (the universal bound — the mac/win tools have no
  built-in timeout) + graceful cancellation (cancel → a distinguishable "cancelled";
  tool missing/unreachable/dialog fails → a graceful error; the missing-tool ladder
  ends in graceful degradation) — design decisions 19/23. Feature tests (cargo) —
  HERMETIC (a FAKE picker binary, the herdr shim pattern; a real dialog can't
  complete in a runner): the success path (the path returned), cancel (graceful),
  failure (tool unavailable → graceful), + unit-level dispatch tests for the
  per-OS ladder. The local-browsing premise is recorded (the dialog appears on the
  SERVER's screen — faithful when browser + server share a host).
- [x] 7.3 **FolderIcon** — a new glyph in `icons.tsx` (consistent with the icon
  set — GearIcon/RefreshIcon family); dark-mode correct.
- [x] 7.4 **The picker icon on BOTH project_dir inputs** — `EssentialSetupDialog.
  tsx` (the dialog input) + `Settings.tsx` (the Project section's project_dir row):
  a folder-icon BUTTON to the right of the input (adjacent flex-row or a wrapper —
  TextInput has no adornment slot; builder's call), a real button + accessible name
  ("Select project directory…"), FOCUS_RING + design-system tokens, a PENDING state
  while the request blocks, populate the input on success (the owner still presses
  Save — populate, NOT auto-save), graceful on cancel/failure (the manual input
  stays available). Dark-mode correct. (Scope: BOTH — the owner's two briefs confirm
  dialog + settings row.)
- [x] 7.5 **The Project pane info section** — a short-and-sweet info section in the
  Project pane stating the PINNED facts (wording the builder's call within them):
  (a) the project folder is the docroot project_dir points at (prompts, workspaces,
  production files live under it); (b) kanbyte.env is the settings file tier where
  overrides persist; (c) prompt files are saved at `<project_dir>/kanbyte/prompts/
  <stage>.md`. Guidance copy — NO gate; dark-mode correct.
- [x] 7.6 **Update this change's GLOSSARY entries** — record the picker + the
  Project group (extend an entry or add a Directory-picker / Project-group entry —
  add-only; this change's own entries, the Batch E §6.6 precedent). Correct any
  stale "Agent runtime" naming for project_dir.
- [x] 7.7 **Batch F e2e legs** (additive; spawn-off; strays 0/0): the Project group
  leads the nav + the refusal links to ?section=project; the icon's presence on both
  inputs + the GRACEFUL FAILURE path (the picker is unavailable in the test
  environment → a graceful message + the input unchanged); the info section renders
  the pinned facts. The SUCCESS path (the OS dialog) is pinned by the cargo feature
  tests (§7.2) — Playwright cannot drive a real OS dialog (honest scope; no attempt
  to fake it). The mac/win legs are unit-level dispatch tests (§7.2), NOT e2e.

## 8. Batch G — New Brief pre-gating (follow-up build; frontend-led)

Owner testing feedback (batch G, 2026-12-30): clicking "+ New Brief" while
project_dir is unset must show the error IN the dialog + grey out the inputs +
disable Create Brief (the owner's ruling on the deferred design call —
design.md §Batch G decisions 27-30). FRONTEND-LED: npm build + Playwright apply;
cargo NOT required (the backend 422 gate + guard are landed; the pre-gating is
client-side UX). CAUTION: live_spawn is seeded true — do NOT launch agents/runs.

- [ ] 8.1 **Pass the prerequisite state to the dialog** — `Board.tsx` already
  carries `essentialConfigIncomplete` (:64-68, data-driven off the essential set);
  pass it (or a prerequisites-aware variant) down to `NewBriefDialog` (which today
  receives only `onCreated` :154). The plumbing (prop down vs a dedicated flag) is
  the builder's call; today the ticket-creation prerequisite set == the essential
  set (project_dir).
- [ ] 8.2 **The pre-emptive gating UI** — `NewBriefDialog.tsx`: while a
  ticket-creation prerequisite is unset, the dialog renders (a) an explicit error
  message (naming the prerequisite + a real link to the Project section —
  `/settings?section=project`, reusing the landed `sectionSlug` + the inline
  refusal's link pattern), (b) the form inputs greyed out (disabled), (c) the
  Create Brief button disabled. The TRIGGER stays clickable (the click opens the
  dialog + reveals the error). Dark-mode correct; the error is readable/associated
  (aria — the builder's call). The error-on-attempt inline refusal (:134-140) +
  the backend 422 STAY as the backstop (unchanged).
- [ ] 8.3 **Batch G e2e legs** (additive; spawn-off; strays 0/0): the blank-slate
  state (project_dir unset) → open "+ New Brief" → the dialog shows the error +
  the inputs + Create Brief are disabled + the link navigates to the Project
  section; set project_dir → the dialog is fully usable (inputs enabled, Create
  Brief per the form rules). The existing error-on-attempt legs SURVIVE (the
  backstop). CAUTION: no agent launches (live_spawn seeded true).

## 9. Gates

- [x] 9.1 **E-gate (cargo)**: `cargo test` + `cargo clippy --all-targets` +
  `cargo fmt` green (the E-gate APPLIES — full-stack; the new feature tests + the
  existing suite). Batch E: cargo re-applies if §6.4 grows the `essential` flag.
  **Batch F: cargo APPLIES** (§7.1 the registry move + §7.2 the endpoint + feature tests).
  **Batch G: cargo NOT required** (frontend-led — the backend 422 gate + guard are landed; the pre-gating is client-side UX).
- [x] 9.2 `npm run types:check` + `npm run check` + `npm run build` clean (build
  before Playwright — e2e serves from public/build). Batch E: applies (frontend-led).
  **Batch F: applies** (§7.3/§7.4 the icon + inputs, §7.5 the info section).
  **Batch G: applies** (§8.1/§8.2 the dialog gating).
- [x] 9.3 Playwright spawn-off green (the new/updated legs, no regression); strays
  0/0 before AND after; no live agents spawned (dev :8000 + the live_spawn gate
  untouched; the scheduler sweep OFF). Batch E: applies (§6.5/§6.7 legs).
  **Batch F: applies** (§7.7 legs). **Batch G: applies** (§8.3 legs — CAUTION:
  live_spawn seeded true; no agent launches).
- [x] 9.4 `openspec validate --all --strict` green (20/20 — this change adds one
  change dir; the known INFO lines expected: 2× "Stage prompts settings section"
  MODIFIED-not-found + the design-system "target spec does not exist; only ADDED
  allowed" line).
- [x] 9.5 No GLOSSARY rewrite (add-only — the three new entries); ADDED-only
  stacking (main specs untouched — no MODIFIED against the existing "First-start
  onboarding" / "project_dir" requirements; the supersession is recorded in
  design.md + the main-spec language flagged for the promotion pass); never promote
  unprompted. Batch E: §6.6 updates this change's own entries (flagged).
  **Batch F: §7.6 updates/extends this change's entries (add-only).** Batch G: the
  "Config dependency" entry may gain a one-line pre-gating note (add-only; builder's call).
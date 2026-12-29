# Tasks — enforce-config-dependencies-and-first-start-guidance

FULL-STACK — the **E-gate (cargo) APPLIES**. Standing rules: no live agents as a
side effect of any test (Playwright spawn-off); strays 0/0 before AND after every
run; no commits (coder leaves changes uncommitted — the parent reviews, re-runs
gates, commits); GLOSSARY add-only; never promote unprompted.

## 1. Backend — the universal dependency mechanism (src/)

- [ ] 1.1 `domain/settings.rs` — add `SettingKey::prerequisites(self) -> &'static
  [SettingKey]` (the declarative registry field; the same accessor pattern as
  group/label/validation/takes_effect). Today every key returns `&[]` (the only
  hard dependency is endpoint→setting — design.md §map); the field is the
  universality hook for current AND future items. A unit test pins the accessor
  exists + returns empty for the current keys (the honest today-state).
- [ ] 1.2 The **shared guard** — `ensure_config_prerequisites(&[SettingKey])` (a
  `SettingsService` method or a domain helper): resolves each required key; on any
  UNSET prerequisite → the unified actionable refusal (422 + the structured body:
  `message` "you must set {label} before {dependent} can be saved" + `prerequisite
  {key, label, section}`). CHECK THE FRAMEWORK DOCS (AGENTS.md — never guess the
  laravel-rust API) for how abort/handlers carry a custom 422 body; the mechanism
  is the builder's call, the OBSERVABLE is pinned (422 + message + structured
  fields).
- [ ] 1.3 `application/settings.rs::set()` — call the guard with
  `key.prerequisites()` before the write (after `refuse_secret`/`validate`,
  alongside the existing AgentDefaultAssigned membership check). Enforcement is
  automatic for every saved item.
- [ ] 1.4 `http/handlers/prompts.rs` — `writable_project_dir()` (:60-67) becomes a
  guard call for `[ProjectDir]` (the hardcoded RAW 422 is REPLACED by the unified
  actionable refusal — design.md decision 2). Both doors (`update` :112,
  `restore_default` :127) inherit it. The message names project_dir (the existing
  e2e toast pin `toContainText('project_dir')` survives).
- [ ] 1.5 `http/handlers/tickets.rs::store` (:120-129) — call the guard for
  `[ProjectDir]` BEFORE `create_brief` (the NEW owner rule — "no ticket can be made
  without essential config"; design.md decision 8 + §Essential config). The refusal
  is the unified actionable 422 (message "you must set the project directory before
  tickets can be created" + the link to the Agent runtime section). The fail-soft
  `try_spawn_for_brief` AFTER creation is UNCHANGED (live_spawn owns readiness).
  Update the `first_start.rs:9` comment to the reconciled reading ("the interface
  never forces a route — browsing free; dependent actions gated" — the supersession
  record; design.md §Reconciliation).
- [ ] 1.6 Feature tests (cargo — the E-gate): the guard helper (unset → the
  structured refusal; set → Ok); the prompts-door refusal (PUT + restore-default
  with project_dir unset → 422 + the structured body); the TICKET-creation gate
  (POST /api/tickets with project_dir unset → 422 + the structured body, no ticket
  created; set → created); `set()` enforcement (a key with a declared prerequisite
  unset → refusal — test the mechanism via the guard or a test fixture; design.md
  §open items records the honest scope: no settings→settings production pair exists
  today). `cargo test` + `cargo clippy --all-targets` + `cargo fmt` green.

## 2. Frontend — actionable-error UX + sign-posting (resources/js)

- [ ] 2.1 `lib/boardActions.ts` — `performActionDetailed` exposes the structured
  prerequisite data (a new return field or a sibling extractor reading
  `body.prerequisite`); `extractErrorMessage`'s top-level `message` read is
  UNCHANGED (the toast + the per-field message keep working).
- [ ] 2.2 `pages/Settings.tsx` — the per-field red `SaveStatus` (:161-178) + the
  field-error renderer render the message + a LINK to the prerequisite's config
  (`/settings?section={slug}` — the landed deep link; the slug from the
  prerequisite's section). Applies to the settings rows AND the Prompts section
  (both save dependent config through the same path). The link is a real control
  (button/anchor) with an accessible name; FOCUS_RING + the design-system tokens.
- [ ] 2.3 The shared toast channel keeps carrying the message (the existing pin
  settings.spec.ts:1166 `toContainText('project_dir')` survives — verify, no
  rework expected).
- [ ] 2.4 **Ticket-creation sign-posting** — the New Brief action (`NewBriefDialog.tsx`
  / the Board's New Brief control) refuses / sign-posts while project_dir is unset:
  disabled-with-reason vs error-on-attempt is the DESIGN's call (the OBSERVABLE is
  pinned: the block + the sign-post — the actionable message + the link — + browsing
  stays free). Design-system tokens + FOCUS_RING + accessible name (a11y).

## 3. Essential-config guidance (resources/js)

- [ ] 3.1 `pages/Board.tsx` — the dismissible **quick-essential-setup dialog** on
  load when project_dir is unset (a board prop or a settings read — the builder's
  call): it states project_dir must be set before DEPENDENT ACTIONS can be used
  (the reconciled reading — not a hard gate), offers a DIRECT input (one `PUT
  /api/settings/project_dir` — reuse the settings row's save path or the parity
  endpoint), and a Close affordance (closeable — browsing stays free). Dismissal
  PERSISTS (mechanism the builder's call — localStorage vs a flag; must not re-nag
  on every reload). Design-system tokens + FOCUS_RING + accessible name (a11y).
- [ ] 3.2 `pages/Board.tsx` — the **persistent amber "!" header indicator** next to
  the Settings gear (the right-aligned header group, :147-179): show-condition =
  project_dir UNSET (essential config incomplete); click → `/settings?section=
  agent-runtime` (the config that needs filling); treatment = the design-system
  WARNING token (amber — the `bg-warning` family the Live indicator uses), glyph
  "!" (the exact glyph/treatment is the design's call — "a amber ! maybe"); it
  SURVIVES dismissing the dialog + disappears once project_dir is set. ADDITIVE —
  the pinned header order (reorder-board-header) is NOT reordered. Real button
  control + accessible name (a11y) + FOCUS_RING + design-system tokens.
- [ ] 3.3 `pages/Setup.tsx` — the wizard copy (:181-183 + the step-1 project_dir
  helper :217-220) states the dependency: project_dir must be set before DEPENDENT
  ACTIONS can be used; the board stays viewable; skip/close remains (configure in
  any order — but dependent actions + saves refuse until set). The min-set
  collection + skip + `setup-project-dir` behaviour are UNCHANGED (copy only).

## 4. E2E (additive legs — spawn-off; strays 0/0 before AND after)

- [ ] 4.1 The prompts-door actionable refusal: project_dir unset → a prompts-pane
  save (content edit or restore-default) → the per-field red indicator (or the
  toast) carries the actionable message + the LINK; the link navigates to the
  Agent runtime section. The existing pin (settings.spec.ts:1166 the toast contains
  'project_dir') SURVIVES.
- [ ] 4.2 The guidance dialog: project_dir unset → the board load shows the
  quick-essential-setup dialog (copy + direct input); setting project_dir in it
  saves (PUT fires, value lands); closing it leaves the board viewable (browsing
  free — never forces a route) + the dismissal persists.
- [ ] 4.3 The wizard copy: /setup renders the "must be set before dependent actions
  can be used" copy (min-set + skip unchanged).
- [ ] 4.4 The prerequisite-set lift: set project_dir → the prompts save succeeds
  (no refusal). Spawn-off throughout (no agents; the dialog + indicator are UI-only).
- [ ] 4.5 **The ticket-creation gate**: project_dir unset → the New Brief action is
  blocked / sign-posted (the actionable message + the link; the design's call on
  disabled-with-reason vs error-on-attempt); the backend refuses POST /api/tickets
  (422, no ticket created). Set project_dir → ticket creation proceeds. Spawn-off
  (the fail-soft spawn is not exercised — no agents).
- [ ] 4.6 **The amber indicator**: project_dir unset → the header shows the amber
  "!" indicator next to the gear; clicking it navigates to `/settings?section=
  agent-runtime`; set project_dir → the indicator disappears. Spawn-off (UI-only).

## 5. GLOSSARY (add-only — three new entries)

- [ ] 5.1 Add **Config dependency**: a setting (or a write endpoint / dependent
  action) that declares another config item as a prerequisite; a dependent SAVE or
  ACTION attempted while the prerequisite is unset is blocked (422 / sign-posted)
  with an actionable message + a link to where the prerequisite is set; the
  interface never forces a route (browsing always free; only dependent actions +
  saves block). Declarative (`SettingKey::prerequisites`) — universal, current AND
  future. Generalizes the project_dir→prompts 422; gates ticket creation.
  (enforce-config-dependencies)
- [ ] 5.2 Add **Essential config**: the config subset that gates dependent actions —
  TODAY `project_dir` (the docroot). Distinct from the D6 wizard MIN SET (project_dir
  + opencode_api_url + opencode_model — the collection set; endpoint/model gate agent
  readiness, owned by the live_spawn gate). A dependent action declares ITS OWN
  prerequisite(s); no blanket min-set gate. (enforce-config-dependencies)
- [ ] 5.3 Add **First-start guidance**: the dismissible quick-essential-setup board
  dialog shown when essential config (project_dir) is unset on a partial-config
  instance (kanbyte.env present) — states the dependency, sets it directly,
  closeable — PLUS the persistent amber "!" header indicator next to Settings (shown
  while essential config is incomplete; click → the config to fill; survives dialog
  dismissal). The board is never hard-gated (guidance + sign-posting, not a gate;
  the reconciled reading — browsing free, dependent actions gated). Covers the shape
  the /setup redirect misses. (enforce-config-dependencies)

## 6. Gates

- [ ] 6.1 **E-gate (cargo)**: `cargo test` + `cargo clippy --all-targets` +
  `cargo fmt` green (the E-gate APPLIES — full-stack; the new feature tests + the
  existing suite).
- [ ] 6.2 `npm run types:check` + `npm run check` + `npm run build` clean (build
  before Playwright — e2e serves from public/build).
- [ ] 6.3 Playwright spawn-off green (the new/updated legs, no regression); strays
  0/0 before AND after; no live agents spawned (dev :8000 + the live_spawn gate
  untouched; the scheduler sweep OFF).
- [ ] 6.4 `openspec validate --all --strict` green (20/20 — this change adds one
  change dir; the known INFO lines expected: 2× "Stage prompts settings section"
  MODIFIED-not-found + the design-system "target spec does not exist; only ADDED
  allowed" line).
- [ ] 6.5 No GLOSSARY rewrite (add-only — the three new entries); ADDED-only
  stacking (main specs untouched — no MODIFIED against the existing "First-start
  onboarding" / "project_dir" requirements; the supersession is recorded in
  design.md + the main-spec language flagged for the promotion pass); never promote
  unprompted.
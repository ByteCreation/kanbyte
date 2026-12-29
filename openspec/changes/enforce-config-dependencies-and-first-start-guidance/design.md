# Design — enforce-config-dependencies-and-first-start-guidance

## Grounding (verified at HEAD e219372 — Task A landed; tree carries the §6.3 fix + this change's untracked dir)

- **The concrete dependency today**: `project_dir` → stage prompts. The write doors
  `PUT /api/prompts/{stage}` (http/handlers/prompts.rs:107-117) + `POST
  /api/prompts/{stage}/restore-default` (:125-129) both call
  `writable_project_dir()` (prompts.rs:60-67), which 422s with the RAW message "the
  project_dir setting is unset — stage prompts live in the project's files" — no
  link, not actionable.
- **The ticket-creation door**: `POST /api/tickets` → `tickets::store`
  (http/handlers/tickets.rs:120-129) creates the opening Brief through
  `PipelineEngine::create_brief`, then fail-soft `try_spawn_for_brief` (the
  live_spawn gate; a spawn failure is audited, never fails the request). **`create_brief`
  does NOT touch project_dir today** (verified — no project_dir reference in the
  pipeline/ticket create path) — the ticket-creation gate is the NEW owner rule
  ("no ticket can be made without essential config"), recorded as such (not a
  generalization of an existing internal dependency). The frontend door is
  `NewBriefDialog.tsx` (posts the parity endpoint `/api/tickets`).
- **The registry** (`domain/settings.rs`): `SettingKey` is an enum with data-driven
  accessors — `as_str`, `group`, `group_description`, `label`, `description`,
  `value_type`, `is_secret`, `validation`, `takes_effect`, `default_value`,
  `validate`. A `prerequisites()` accessor slots in as the next field (the same
  pattern; new keys declare additively). `ProjectDir`'s group is "Agent runtime"
  (the `_ =>` fallthrough; slug `agent-runtime`) — the refusal/indicator link
  destination.
- **The save path** (`application/settings.rs::set` :146-181): refuse_secret →
  `key.validate` → the HARDCODED `AgentDefaultAssigned` membership check (:156-172)
  → `ensure_first_start` → `conf::set` → `record_config_change`. The guard call
  slots in before the write.
- **The first-start gate** (`http/middleware/first_start.rs`): redirects to `/setup`
  ONLY while kanbyte.env is MISSING; `ensure_first_start()` (application/settings.rs
  :107-139) one-shot-migrates any instance carrying db/env settings → writes
  kanbyte.env → `present()` holds → the redirect never fires (the dev instance is
  unaffected → the owner never saw the wizard). The board is NEVER hard-gated
  (:9 — "writing a brief needs no agent config" — SUPERSEDED below, §Reconciliation).
- **The board header** (`resources/js/pages/Board.tsx:118-180`): order pinned
  (reorder-board-header/board-ui) — brand → Live → New Brief → tag filter LEFT;
  theme toggle + Settings gear (the `open-settings` button, furthest right) in the
  right-aligned group. The amber indicator is an ADDITIVE control next to the gear
  (no reorder of the pinned order). The Live indicator already uses the
  design-system `bg-warning` token — the amber/warning treatment exists.
- **The wizard** (`Setup.tsx`): 3 steps (Connection→Model→Review); collects project_dir
  DIRECTLY at step 1 (`setup-project-dir` testid, :221-231). The copy (:181-183) frames
  it OPTIONAL ("the board stays usable either way — you can skip and configure later in
  Settings") — it does NOT say "must be set before the app can be used."
- **The error path** (frontend): `performActionDetailed` (boardActions.ts:118-140) →
  `extractErrorMessage` (:40-57, reads the top-level `message`) → the per-field red
  `SaveStatus` (Settings.tsx:161-178, renders the API message, persists per §10) +
  the shared toast channel (`reportActionError`). The e2e pin settings.spec.ts:1166
  asserts the refusal toast `toContainText('project_dir')` — the new message must
  keep 'project_dir' (it does: it names the prerequisite).
- **Deep links**: `/settings?section={slug}` is landed (main settings spec "URL-
  addressable settings sections"; Settings.tsx:53-55, :1294-1300) — the refusal +
  indicator links navigate there.
- **No openspec pins the raw 422 message** (verified — grep over all active change
  specs: NONE; only the e2e toast pin). No conflict with any unpromoted delta.

## Mechanism (the universal dependency model) — DECISION (cycle-1 confirmed)

**Declarative `prerequisites()` on `SettingKey` + a shared guard helper.** Chosen
over per-dependency hardcoded checks (the status quo) because the owner's rule is
"universal across all config … current and future": a declarative registry field
means a new setting declares its prerequisites once and inherits enforcement
automatically; the guard is written once and every save path + dependent endpoint
calls it.

- `SettingKey::prerequisites(self) -> &'static [SettingKey]` — the same accessor
  pattern as the rest of the registry; TODAY every key returns `&[]` (the only hard
  dependency is endpoint→setting, below), but the field is the universality hook.
- **The shared guard** (`ensure_config_prerequisites(&[SettingKey])` or a
  `SettingsService` method): resolves each required key; on any UNSET prerequisite
  → the unified actionable refusal.
- **`set()` calls the guard** with `key.prerequisites()` before writing — every
  saved item is enforced (automatic for future items).
- **The prompts doors declare their own requirement**: `writable_project_dir()`
  becomes a guard call for `[ProjectDir]` — the endpoint→setting dependency is
  declared at the endpoint (the same guard, the same refusal). The hardcoded 422 is
  REPLACED (generalized), not duplicated.
- **The ticket-creation door declares its requirement**: `tickets::store` calls the
  guard for `[ProjectDir]` BEFORE `create_brief` (the new owner rule). The fail-soft
  `live_spawn` spawn after creation is UNCHANGED.

### The dependent-ACTIONS map (cycle-2 — the generalization beyond saves)

The owner: "any action dependant on config is blocked until the config is filled
in." Each dependent action declares its prerequisite(s); there is NO blanket
min-set gate (see §Essential config):

| Dependent action | Prerequisite | Mechanism |
|---|---|---|
| Ticket creation (`POST /api/tickets`) | `project_dir` | NEW owner rule — `store()` guard call before `create_brief` |
| Saving dependent config (`PUT /api/settings/{key}`) | the key's declared `prerequisites()` | the guard in `set()` (automatic, future-proof) |
| Prompts write doors (content / model / restore-default) | `project_dir` | existing — generalized by the guard |
| Agent spawn / Go trigger | `live_spawn` gate owns readiness | UNCHANGED — fail-soft spawn; config-dependency adds the prerequisite refusal where a spawn path declares one (none today) |
| `agent.default_assigned` save | registry membership | EXISTING referential validation (set() :156-172) — KEPT AS-IS (not a prerequisite-unset dependency; the registry is not a setting key) |

## Essential config (the gating subset) — DECISION (FLAGGED for reviewer/owner)

**Essential config = `project_dir`** (the gating prerequisite for the named
dependent actions). Rationale:
- The owner's whole directive family centers on project_dir ("if project dir isn't
  set…"; the dialog "guide the user to set core dependant config such as project
  dir"); the refinement's "quick essential setup" dialog offers project_dir.
- The D6 MIN SET (project_dir + opencode_api_url + opencode_model — the wizard's
  collection set, archived add-file-driven-config design) stays the WIZARD's set.
  endpoint/model gate AGENT READINESS (spawn delivery/thinking), which the
  live_spawn gate + spawn-time warnings already own (fail-soft) — NOT ticket
  creation. Blocking ticket creation on endpoint/model would conflate ticket
  creation with agent execution.
- Each dependent action declares ITS OWN prerequisite (the map above) — no blanket
  gate; a future action that needs more declares more.

**FLAG**: if the owner wants ticket creation to ALSO require opencode_api_url +
opencode_model (the full min-set), that is a one-line extension of the ticket door's
guard call (`[ProjectDir, OpencodeApiUrl, OpencodeModel]`) — recorded here, NOT
silently decided. The lean (project_dir-only) is what the spec pins.

## Wire (the actionable refusal) — DECISION (cycle-1 confirmed; mechanism is the builder's)

The 422 body carries the top-level `message` (UNCHANGED shape — `extractErrorMessage`
keeps working) PLUS structured additive fields: `prerequisite: { key, label,
section }` (the key e.g. `project_dir`, the label "Project directory", the section
"Agent runtime"). The frontend: `performActionDetailed` exposes the structured part
(a new return field or a sibling extractor); `SaveStatus` / the field-error renderer
renders the message + a LINK (`/settings?section={slug}`); the toast keeps carrying
the message (the existing pin survives). HOW the framework's abort carries a custom
body (vs a hand-built 422 Json response) is the BUILDER's call per AGENTS.md
(check the installed laravel-rust docs — never guess the framework API). The spec
pins the OBSERVABLE: 422 + actionable message + a working link, on every surface.

## Sign-posting (what "blocked with clear sign-posting" looks like) — DECISION

Per dependent action, the block carries the SAME actionable shape as the config-save
refusal: an actionable message ("you must set X before Y") + a link to where X is
set. PLUS the persistent amber indicator (§Indicator) is the AMBIENT sign-post that
survives dismissing the dialog. For the New Brief action specifically,
disabled-with-reason vs error-on-attempt is the DESIGN's call (the OBSERVABLE is
pinned: the block + the sign-post + browsing stays free) — the builder picks per the
design system. The ticket-creation refusal message: "you must set the project
directory before tickets can be created" + the link to the Agent runtime section.

## Guidance (the quick-essential-setup dialog) — DECISION (fork (a) SETTLED: YES)

**Extend the guidance to PARTIAL-CONFIG instances** (kanbyte.env present, project_dir
unset) — a dismissible quick-essential-setup dialog on the board's load. Rationale:
the owner's core complaint is "I've never seen this prompt"; a fresh-install-only fix
would STILL never reach the owner's (and every migrated/dev) instance. The owner's
intent ("make it clear … and set the config directly in the prompt"; "user can close
the prompt to configure things in the order they like") maps exactly to: a
dismissible board dialog with a direct project_dir input. The dialog states the
config must be set before DEPENDENT ACTIONS can be used (the reconciled reading —
not "before the app can be used" as a hard gate). The `/setup` redirect stays as-is
(fresh installs); the dialog covers the partial-config shape the redirect misses.
DISMISSAL PERSISTS (mechanism the builder's call — localStorage vs a flag; it must
not re-nag on every reload). **Fork (a) SETTLED by the owner + cycle-1 reviewer:
YES, firm** — the revision ADDS to req 2 (the indicator); it does not change fork (a).

## Indicator (the persistent amber "!" header warning) — DECISION (cycle-2 NEW)

The owner: "have a warning in the top menu next to settings, a amber ! maybe and
then when clicked user is taken to config that needs filling in."

- **Show-condition**: essential config (`project_dir`) UNSET — the same condition
  as the dialog; data-driven (if the essential-config set grows, the indicator's
  condition follows it).
- **Placement**: the board header, NEXT TO the Settings gear (the right-aligned
  group, Board.tsx:147-179) — additive; the pinned header order (reorder-board-header)
  is NOT reordered.
- **Click destination** (cycle-2; SUPERSEDED by batch E): originally "the config
  that needs filling — `/settings?section=agent-runtime`" (the landed deep link).
  **Batch E SUPERSEDES**: clicking the "!" REOPENS the quick-essential-setup
  dialog (clearing the persisted dismissal) — the owner's "clicking the ! rings
  the popup back." The gear → /settings stays (the full-settings route remains
  reachable; the dialog copy "Set it now, or later in Settings" is unchanged).
- **Treatment**: the design-system WARNING token (amber — the `bg-warning` family
  the Live indicator already uses); glyph "!" (owner: "a amber ! maybe" — the exact
  glyph/treatment is the design's call). Persistent (survives dismissing the
  dialog); disappears once project_dir is set. Real button control + accessible
  name (a11y) + FOCUS_RING + design-system tokens.

## Reconciliation (SUPERSESSION recorded) — "never hard-gated" vs "no ticket without essential config"

The owner's refinement SUPERSEDES the landed principle:
- **SUPERSEDED**: `first_start.rs:9` "the board is NEVER hard-gated: writing a
  brief needs no agent config" + the archived add-file-driven-config soft-gate
  rationale ("writing a brief is a human action needing no agent config"). The
  owner NOW: "no ticket can be made without essential config."
- **RECONCILED READING of "the board is NEVER hard-gated"**: **the interface NEVER
  FORCES A ROUTE — browsing/viewing is ALWAYS free** (the user clicks around to see
  the interface); only config-DEPENDENT ACTIONS + SAVES block, each with clear
  sign-posting of how to resolve. It does NOT mean "no action is ever gated."
- The dialog is GUIDANCE (dismissible, states the dependency, offers direct config);
  the indicator is the PERSISTENT sign-post; neither is a gate. Closing the dialog
  leaves the board fully viewable; ticket creation + dependent saves still block
  with sign-posting until project_dir is set.
- **ADDED-only stacking**: the main-spec pin (settings spec :153 "the board is
  never hard-gated") is NOT MODIFIED. The supersession is recorded HERE; the
  main-spec language is **FLAGGED for the promotion pass** (annotate "never
  hard-gated" as "browsing free; dependent actions gated — see
  enforce-config-dependencies"). The builder updates the `first_start.rs:9` comment
  to the reconciled reading when it lands the ticket gate.

## Batch E — dark-mode test feedback (grounding + decisions)

Owner testing feedback (verbatim): "the popup alrtign to essential config the title
can't be read on dark mode, check it. when press x and the ! appears, clicking the
! rings the popup back. in config the essential config needs to be at the top, and
if not set amber text states that is has to be filled in & is essential"

### Batch E grounding (verified at HEAD 25a23ec — impl landed 309ea74)

- **The dialog title bug is real**: `EssentialSetupDialog.tsx:127` — `<h2
  id="essential-setup-heading" className="text-base font-semibold">` carries NO
  text color; the card surface is `CARD_FLOATING_CLASSES` (dark:bg-zinc-900) and
  the title inherits the board page's dark-mode text (near-black) → dark-on-dark.
  The description paragraph right below (:130) HAS `dark:text-zinc-400` — only the
  title is missing its color. The sibling-overlay heading convention
  (`ConfirmPopup.tsx:145`) = explicit `text-zinc-700 dark:text-zinc-200`.
- **The indicator navigates, it does not reopen**: `Board.tsx:197` — `onClick={()
  => router.visit('/settings?section=agent-runtime')}` (aria-label "open the Agent
  runtime settings"). The dialog's dismissal state is INTERNAL to
  `EssentialSetupDialog` (:38-45; `open = incomplete && !dismissed && !saved`, :51;
  `DISMISSAL_KEY = 'kanbyte:essential-setup-dismissed'`, :27). Board renders it
  (:241) with just the `incomplete` prop. A "!"-triggered reopen MUST clear/bypass
  the stored flag or nothing renders; the open state must be lifted / signalled.
- **The essential-set hook EXISTS**: `SettingKey::ESSENTIAL`
  (`domain/settings.rs:196` = `&[SettingKey::ProjectDir]`; pinned :885) — the
  data-driven hook for essential-first ordering + the amber note (current AND
  future: the set grows → the ordering + note follow).
- **The Settings nav is registry-ordered**: `Settings.tsx:1276-1312` — groups in
  registry order (the server's order), with the dedicated Prompts section inserted
  before Developer (the Developer-last invariant). Essential-first pinning must
  preserve the Prompts-before-Developer invariant + registry order among the rest.
- **The row structure** (`Settings.tsx:394-407`): line 1 = label + key chip +
  source badge (+ a `Badge tone="warning"` "secret" badge convention exists) —
  the amber essential note rides this area (a warning-tone badge or amber text).

### Batch E decisions

12. **Dialog title dark-mode legibility** — the h2 carries an explicit light/dark
    text color matching the sibling-overlay heading convention (ConfirmPopup's
    `text-zinc-700 dark:text-zinc-200` family — the exact tokens are the design
    system's call). OBSERVABLE: legible on the dark floating card in dark mode;
    light mode unchanged. The owner tests in DARK mode — every guidance surface
    is dark-mode correct.
13. **"!" reopen clears the dismissal PERMANENTLY** — the "!" click removes the
    stored `kanbyte:essential-setup-dismissed` flag (so the dialog renders) +
    reopens it. Rationale: dismissal means "not now" (Later/Escape/backdrop); an
    explicit "!" click is the INVERSE intent ("show me now") — leaving a stale
    flag would be surprising. If the user closes again, the flag RE-PERSISTS (the
    no-re-nag doctrine holds); a successful save never sets the flag (unchanged).
    A session-scoped override was considered + rejected (extra mechanism for
    marginal benefit; the permanent clear keeps the doctrine coherent).
14. **The reopen mechanism is the builder's call** — lifted state (Board owns
    dismissed + forced-open; the dialog becomes controlled) vs an imperative
    handle (ref + open()) vs a reopen-signal prop. The spec pins the OBSERVABLE:
    "!" click reopens the dialog even after a manual dismissal; the accessible
    name matches the reopen action (the current "open the Agent runtime settings"
    label is updated).
15. **Essential-first pinning (structural + data-driven)** — every registry group
    carrying an essential setting (per `SettingKey::ESSENTIAL`) pins to the TOP
    of the Settings section nav, REGARDLESS of set state (structural — the owner:
    "the essential config needs to be at the top"); registry order is preserved
    among the rest + the Prompts-before-Developer invariant is unchanged. Future
    essential settings' groups lead too (the set grows → the ordering follows).
    **SCOPE READING (flagged for owner correction at review)**: "at the top" =
    SECTION/GROUP ordering (the essential group leads the nav), NOT row-order
    within a section.
16. **The amber essential note** — an UNSET essential setting's row carries amber
    (warning-token family — consistent with the "!" indicator + the secret badge)
    text stating it is essential and has to be filled in; the note CLEARS once
    set; universal (future essential settings inherit — data-driven). Dark-mode
    correct. The settings listing exposes which settings are essential (an
    additive `essential` field on the serialized setting — builder's call; cargo
    gate applies if the listing grows the field).
17. **Batch E scope call — AMEND the still-UNPROMOTED delta** (NOT a new stacked
    change): the "!"-reopen refinement directly contradicts this delta's indicator
    scenario (click → settings deep link); a new stacked change would promote
    contradictory ADDED-only pins. The delta is unpromoted (the owner's promotion
    gate hasn't run) + the dialog-title/prominence refinements belong to the same
    guidance feature → amend in place (the same doctrine as the F1 correction
    round + the cycle-2 fold-in). The implementation landed (`309ea74`); the
    batch-E amendment rides the follow-up build.

## Decisions

1. **Declarative `prerequisites()` + shared guard** (mechanism §Mechanism) — the
   universality hook; endpoint→setting declared at the endpoint. (cycle-1 confirmed)
2. **The prompts 422 is generalized, not duplicated** — `writable_project_dir()`
   → the guard; one refusal shape everywhere. (cycle-1 confirmed)
3. **`agent.default_assigned` membership stays as-is** — referential validation,
   not a prerequisite-unset dependency (map §). (cycle-1 confirmed)
4. **The structured 422 body** (additive `prerequisite` fields; `message` unchanged)
   — the link needs structure; the message shape keeps the existing pin +
   `extractErrorMessage` working. Mechanism = builder's (framework docs).
   (cycle-1 confirmed)
5. **Guidance extends to partial-config instances** (fork (a)) — the dismissible
   quick-essential-setup board dialog. **SETTLED: YES, firm** (owner + cycle-1
   reviewer).
6. **The reconciliation** (guidance-not-gate) — recorded above; the main-spec pin
   stands (ADDED-only); the supersession of "writing a brief needs no agent config"
   is recorded + the main-spec language flagged for the promotion pass.
7. **ADDED-only, new change dir** — no MODIFIED against main; no conflict with the
   F1 round or FOURTH/FIFTH; promotes on the owner's gate, no ordering constraint.
8. **Ticket creation is gated** (cycle-2 NEW owner rule) — `tickets::store` guard
   call for `[ProjectDir]` before `create_brief`; the fail-soft live_spawn spawn
   unchanged. NOT a generalization of an existing internal dependency (create_brief
   doesn't touch project_dir today) — a NEW rule the owner settled.
9. **Essential config = project_dir** (cycle-2) — the gating subset; the D6 min-set
   stays the wizard's set (endpoint/model gate agent readiness, owned by live_spawn).
   FLAGGED: the owner can extend the ticket door to the full min-set (one line).
10. **The persistent amber indicator** (cycle-2 NEW) — header next to the gear,
    show while project_dir unset, click → agent-runtime section, warning token,
    survives dialog dismissal, disappears once set. Additive (pinned header order
    intact).
11. **Saves → actions generalization** (cycle-2) — the blocking covers dependent
    ACTIONS (ticket creation named; agent spawn mapped — live_spawn still owns
    readiness), not just saves; browsing stays FREE ("never forces a route").

## Open items for the reviewer

### Cycle-2 points — ALL CONFIRMED (cycle-2 green light, no fold-ins)

- ~~Essential-config subset (project_dir-only vs D6 min-set)~~ — CONFIRM (project_dir-only lean; the min-set extension recorded as a one-line option).
- ~~The dependent-actions map~~ — CONFIRM.
- ~~The sign-posting shape~~ — CONFIRM.
- ~~The supersession mechanism under ADDED-only~~ — CONFIRM.
- ~~The indicator spec (cycle-2 shape)~~ — CONFIRM (SUPERSEDED by batch E's reopen — see §Batch E).
- ~~The merged req 2~~ — CONFIRM (batch E ADDS a third requirement — essential-config prominence — without splitting req 2).

### Batch E points (NEW — adjudicate)

- **The dialog title dark-mode fix** (explicit light/dark color, sibling-overlay
  convention; dark-mode correct). CONFIRM or redirect.
- **The "!" reopen clears the dismissal PERMANENTLY** (decision 13 — the inverse-
  intent rationale; closing again re-persists; a save never sets the flag) vs a
  session-scoped override (considered + rejected). CONFIRM or redirect.
- **The reopen mechanism is the builder's call** (lifted state vs imperative
  handle vs signal prop; observable pinned). CONFIRM.
- **Essential-first pinning is STRUCTURAL + data-driven** (decision 15 — the
  essential group leads regardless of set state; future essential settings'
  groups lead too; Prompts-before-Developer invariant preserved). CONFIRM or
  redirect.
- **The SCOPE READING** — "at the top" = SECTION/GROUP ordering, NOT row-order
  within a section (decision 15). CONFIRM or flag for owner correction.
- **The amber essential note** (decision 16 — warning-token, per-row when unset,
  clears when set, universal, dark-mode correct; the additive `essential` field
  on the listing = builder's call). CONFIRM.
- **The batch E scope call** — AMEND the still-unpromoted delta (decision 17 —
  the reopen contradiction + the single-promotion coherence). CONFIRM or redirect
  (a new stacked change would promote contradictory pins).
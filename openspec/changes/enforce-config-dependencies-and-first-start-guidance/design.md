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

## Batch F — the Project group + directory picker + info section (grounding + decisions)

Owner testing feedback (THREE briefs, consolidated — verbatim):

1. **Picker (FIRST)**: "add a directory icon to the right of the input box. if clicked
   it opens an os dialog box that allows you to select the project dir from a gui and
   populate the inout box with the resulting path" (typo "inout" = input).
2. **Scope expansion (SECOND)**: "Add \"Project\" as top nav item in settings, move
   Project directory config there. in this settings config add a directory icon to the
   right of the input box… also add info box here describing project folder,
   kanbyte.env, where the prompt fiels get saved, have a short and sweet info section
   on the project setup" (typo "fiels" = files).
3. **Cross-platform (THIRD — settles the mechanism the owner pre-answered)**: "for the
   dir picker gui - this has to run on linux, mac, windows, make sure it can. needs to
   be cross platform. preference is browser handles it but if that's not possible pick
   something that works on different os / window mangers / etc" (typos "mangers" =
   managers).

THE CONSOLIDATED SCOPE (four parts):
1. A new **"Project" registry group** = top-level nav item (the data-driven essential
   pinning puts it on TOP automatically — the Batch E mechanism, no new pinning code).
2. **project_dir moves Agent runtime → Project** (+ ripples: the refusal section slug,
   stale "Agent runtime" wording, GLOSSARY, the pane-description test, wizard copy).
3. **Directory-picker icon on BOTH inputs** (the guidance dialog + the Project section
   row) → a CROSS-PLATFORM native OS dialog → populate, NOT auto-save.
4. **Short-and-sweet info section in the Project pane**: project folder (docroot) /
   kanbyte.env (file tier) / prompt files at `<project_dir>/kanbyte/prompts/<stage>.md`.

### THE HARD TECHNICAL REALITY — browser-first is NOT POSSIBLE (the spec faces it)

The owner's preference was **browser-first** — but that is NOT POSSIBLE on ANY
platform: a universal security limitation, not an implementation gap:

- **`<input type="file" webkitdirectory / directory>`** (Chrome/Edge/Firefox/Safari
  all support it): opens the OS folder dialog but exposes only the folder **NAME** and
  **relative** file paths (`webkitRelativePath`) — NEVER the absolute path.
- **`window.showDirectoryPicker()`** (File System Access API — Chromium-only anyway):
  the handle exposes `.name` — no path.
- **Drag-and-drop folder**: the non-standard `File.path` property was removed from
  Chrome years ago; nothing standard remains.

`project_dir` NEEDS the ABSOLUTE path (the docroot rides the connection header;
prompts resolve under it). So the picker CANNOT populate the input from a browser-side
dialog on any OS. The faithful mechanism remains the **SERVER-SIDE native dialog** —
and the owner's cross-platform requirement now pins it. The spec records this verdict +
reasoning so the owner sees it was TRIED-THEN-REJECTED, not ignored.

### Batch F grounding — picker (verified at HEAD 797b8b0)

- **zenity IS installed** (`/usr/bin/zenity`); the running dev server (the kanbyte.env
  dev instance) HAS `DISPLAY=:0` + `WAYLAND_DISPLAY=wayland-1` in its process
  environment and runs as the owner's user (adam) on the display host — a
  server-spawned zenity dialog WOULD appear on the owner's screen. (The reviewer
  re-verified the display env at the CURRENT server process after a restart — the
  substance holds; no PID is cited since it goes stale on restart.)
- **THE CROSS-PLATFORM MATRIX** (the exact ladder/dispatch is the builder's call;
  the OBSERVABLES are what the spec pins):
  - **LINUX**: `zenity --file-selection --directory` (GTK — works across window
    managers given a display; PRESENT on this dev host) with fallbacks `kdialog
    --getexistingdirectory` (KDE) / `yad` (lightweight, any WM) — a missing-tool
    ladder ending in graceful degradation.
  - **MACOS**: `osascript 'choose folder'` (AppleScript — built into every macOS,
    native dialog, no dependencies).
  - **WINDOWS**: PowerShell `System.Windows.Forms.FolderBrowserDialog` (built into
    Windows 10/11 via PowerShell 5.1 — native dialog, no dependencies);
    `SelectedPath` returns the ABSOLUTE path.
  - Platform dispatch via `cfg!`/`std::env::consts::OS` (the Rust-idiomatic route);
    the spawn is the builder's design detail.
- **WINDOWS PATH SEMANTICS**: drive letters/backslashes populate the input AS-IS;
  the existing input validation applies (same rules as manual entry).
- **TESTABILITY** (for the builder brief): the e2e suite runs on Linux but a REAL
  zenity dialog can't complete in a runner — the HERMETIC doctrine applies (the
  spawn/dispatch tested against a FAKE picker binary, like the herdr shim tests;
  the real dialog is owner-manual verification). The cross-platform legs (mac/win)
  are spec-pinned observables + unit-level dispatch tests, NOT e2e.
- **TextInput has NO adornment/suffix slot** (`resources/js/components/ui/
  TextInput.tsx` — a plain `<input>` + the error state) → the picker icon is
  ADJACENT (a flex row: input + button) or a wrapper the builder adds; the
  observable ("to the right of the input box") is pinned, inside-vs-adjacent is
  the design's call.
- **No folder glyph exists** in the icon set (`icons.tsx`: Check/Pencil/Pause/
  Clock/Agent/Plus/Triangle/X/Warning/Refresh/Sun/Moon/Rocket/Gear) → the builder
  adds a FolderIcon consistent with the set.
- **kanbyte ALREADY spawns real processes** (herdr `Command::new` —
  `src/infra/herdr/mod.rs:123`/`:768`; the opencode agents via live_spawn) → a
  fixed dialog utility is the SAME trust domain (the security reasoning below).
- **`config_changed` is the SSE channel for CONFIG changes** (settings.rs:22, D9)
  — NOT a picker-result channel; an async picker would need a NEW frame (more wire
  surface).
- **No existing zenity/GUI-spawn endpoint** — the picker would be the FIRST.
- **The two input sites**: the guidance dialog's project_dir TextInput
  (`EssentialSetupDialog.tsx:135-151`) + the Settings → Agent runtime project_dir
  row's TextInput (`Settings.tsx:467`, the Batch E amber row — which MOVES to the
  Project group, see below).

### Batch F grounding — the Project group + info box (verified at HEAD 797b8b0)

- **Registry group mechanics** (`src/domain/settings.rs`): the `group()` match arms —
  Theme→"Appearance", LiveSpawn→"Developer", AgentDefaultAssigned→"Agents",
  DEFAULT ARM → "Agent runtime" (:232). project_dir currently rides the DEFAULT arm;
  the move = a NEW explicit arm (e.g. `Self::ProjectDir => "Project"`).
- **SYNERGY with Batch E**: `ESSENTIAL = &[ProjectDir]` (:196) and the essential-first
  pinning is DATA-DRIVEN ("the group carrying essential settings pins to the TOP") —
  so the new Project group AUTOMATICALLY pins to the top of the nav; the owner's
  "top nav item" is satisfied by the LANDED mechanism, not new code. BUT the Batch E
  spec wording "the group carrying essential settings — Agent runtime today" is STALE
  → amended to "Project today" (done in this amendment).
- **`group_description()`** (:241) needs a "Project" entry — the test
  `every_registry_group_carries_a_pane_description` (:691) requires every REGISTRY
  group to carry one (absence is graceful only for unknown groups).
- **What stays in "Agent runtime" after the move**: opencode_model, opencode_api_url,
  herdr_bin, heartbeat_timeout_seconds, stall_timeout_seconds, high_thinking,
  kanbyte_api_base, opencode_password (all default-arm riders) — the lane/reviewer
  decides whether its pane description needs rewording (the "reaches the agent
  runtime — model pins, endpoints, and the stall sweep's timing" copy still fits).
- **Section-slug RIPPLE**: the structured 422 refusal carries {key, label, section} —
  project_dir's section becomes "project" (slug off the group name, "Agent
  runtime"→agent-runtime pattern) → the e2e refusal-link legs asserting
  ?section=agent-runtime for project_dir (e2e/config-dependencies.spec.ts:95-101,
  :223) update to ?section=project; the SaveStatus prerequisite link + the deep-link
  mechanism follow the registry automatically. The Batch E indicator REOPEN (no
  navigation) is unaffected.
- **Prompt-file save path** (the info-box fact): `<project_dir>/kanbyte/prompts/
  <stage>.md` (`src/application/stage_prompts.rs:103` — `project_prompts_dir =
  PathBuf::from(project_dir).join("kanbyte").join("prompts")`).
- **kanbyte.env story for the info box**: the settings FILE tier (overrides persist
  here; infra/conf discovery prefers the override, falls back to the cwd default; the
  dev instance's is kanbyte/kanbyte.env). Keep the copy short/sweet/ACCURATE — the
  lane pins the observable content (what the info box must say, fact-checked) and
  leaves wording to the builder within the pinned facts. The info box is guidance
  copy — same doctrine as the wizard copy (no gate).
- **Wizard (setup) copy check**: `Setup.tsx` has NO stale "Agent runtime" naming
  (verified — no `agent-runtime`/`Agent runtime`/`section=` references) → no wizard
  copy change needed for the move.

### Batch F decisions

18. **Server-side native picker, CROSS-PLATFORM** (the only faithful mechanism) —
    the endpoint spawns the platform's native dialog utility via a per-OS ladder
    (LINUX: `zenity --file-selection --directory` → `kdialog --getexistingdirectory`
    → `yad`; MACOS: `osascript 'choose folder'`; WINDOWS: PowerShell
    `System.Windows.Forms.FolderBrowserDialog`), dispatched via `cfg!`/`std::env::
    consts::OS`. The exact ladder/dispatch is the builder's call; the OBSERVABLE
    (a native dialog opens on every platform + the absolute path populates the
    input) is what the spec pins. The chosen ABSOLUTE path returns to the frontend
    and populates the input (the owner STILL presses Save — populate, NOT auto-save,
    per the owner's words). Windows drive letters/backslashes populate AS-IS (the
    existing validation applies).
19. **UX shape — BLOCKING request + pending-state + server-side timeout + graceful
    cancellation** (the lean): one round-trip matches the observable; the SERVER
    bounds the block with its own timeout (platform-agnostic — zenity's `--timeout`
    is a Linux convenience, but the macOS/Windows tools have NO built-in timeout, so
    the server-side bound is the universal mechanism); cancel (the dialog exits
    non-zero / the owner dismisses) → the input unchanged + graceful (no error — the
    owner cancelled deliberately); the button shows a pending state while the
    request blocks (the Button primitive's `pending`/`pendingLabel` props exist).
    **Orphan wrinkle** (recorded honestly): if the owner closes the browser tab
    mid-pick, the OS dialog is orphaned (bounded by the server-side timeout).
    **Async alternative REJECTED for now** (request kicks the dialog; the path
    arrives via a new SSE frame / poll) — `config_changed` is config-only + a new
    frame is wire surface for marginal benefit; FLAGGED as a redirect option for the
    reviewer/builder.
20. **Scope — BOTH inputs** (the guidance dialog + the Project section row): the
    universal-first doctrine has governed this feature throughout (the essential set
    grows → the behavior follows; the refusal/guidance applies to EVERY surface); the
    Project section row is the SAME project_dir input (the Batch E amber row + the
    new Project group make it discoverable). The owner asked for BOTH in two messages
    (the first brief = the popup; the second = "in this settings config" = the Project
    section) — the call is BOTH. **The popup-only flag is RESOLVED** (the owner's
    second brief confirms the settings-row input) — no correction needed.
21. **Icon placement + treatment** — "to the right of the input box": adjacent
    (flex row) or a wrapper (builder's call — TextInput has no adornment slot);
    the FolderIcon glyph (builder adds, consistent with the icon set); a REAL
    button + accessible name ("Select project directory…"); FOCUS_RING +
    design-system tokens; **dark-mode correct** (the owner tests in dark mode).
22. **Security — acceptable for the localhost-only dev instance** (reasoning; the
    reviewer adjudicates): kanbyte is a localhost-only dev tool that ALREADY spawns
    real processes (herdr, the opencode agents); the picker spawns a FIXED dialog
    utility with FIXED flags on EVERY platform (no arbitrary-command surface — only
    the owner's selection varies); the returned path is validated by the existing
    project_dir validation (absolute path). **LOCAL-BROWSING PREMISE (stated
    honestly — sharpened by the cross-platform requirement)**: the server-side dialog
    appears on the SERVER HOST's display. The mechanism is faithful when browser +
    server SHARE a host (the dev/local deployment — the owner's setup: browsed
    locally, owner sits at this host). For a REMOTE browser the dialog would appear
    on the server's screen (useless). The spec names this premise as a requirement on
    the deployment (the picker is faithful on a local / browser+server-same-host
    deployment) — it does NOT pretend remote works. Degradation: the icon still works
    (the dialog pops on the host) — the spec records the premise; the reviewer +
    builder adjudicate the cleanest honest framing.
23. **Failure modes (each observable pinned — CROSS-PLATFORM)**: tool missing /
    dialog fails / owner cancels → a graceful structured message, the manual input
    stays fully available (guidance-never-gate — the picker is a convenience, never
    the only door). Specifically: the dialog utility is missing/unreachable (any
    platform) → a graceful error + the input unchanged (no crash); dialog fails to
    open → graceful; cancel/dismiss (owner closes the OS dialog) → the input
    unchanged + graceful (no error); timeout (the server-side bound expires) →
    graceful (as cancel, or a gentle "the picker timed out" message — the builder's
    call); path with spaces/newlines (or Windows drive letters/backslashes) → trimmed
    + the existing input validation applies (same rules as manual entry). The
    missing-tool ladder (zenity → kdialog → yad) ends in graceful degradation if
    every tool is absent.
24. **Batch F scope call — AMEND the still-UNPROMOTED delta** (the Batch E
    precedent): the Project group + picker + info box are all essential-config
    guidance territory (the same feature — the Project section is this change's
    surface, the dialog input is req 2, the prominence is req 3); the delta is
    unpromoted; amending in place keeps the feature coherent for the single
    promotion. **FLAGGED alternative**: a new stacked change (preserves the landed
    batch's history) — the reviewer adjudicates.
25. **Project registry group (the move)** — project_dir moves from the "Agent
    runtime" default arm to a NEW explicit "Project" group
    (`Self::ProjectDir => "Project"`). The essential-first pinning (data-driven,
    Batch E landed) places the Project group at the TOP of the nav AUTOMATICALLY —
    the owner's "top nav item" is satisfied by the LANDED mechanism, no new pinning
    code. `group_description()` gains a "Project" entry (the registry test requires
    every group to carry one). "Agent runtime" keeps the remaining default-arm riders
    (model pins, endpoints, timing) — its pane description still fits (the reviewer
    decides whether rewording is needed). **RIPPLE**: the refusal section slug
    becomes "project" (the e2e refusal-link legs update ?section=agent-runtime →
    ?section=project); stale "Agent runtime today" wording corrects (spec + GLOSSARY);
    the SaveStatus deep link follows the registry automatically; the Batch E indicator
    REOPEN (no navigation) is unaffected. The wizard (Setup.tsx) has no stale naming
    (verified) — no copy change.
26. **Project pane info section (pinned facts, builder wording)** — a short-and-sweet
    info section in the Project pane. The spec pins the OBSERVABLE facts the section
    must state (fact-checked): (a) the project folder is the docroot project_dir
    points at (prompts, workspaces, and the production files live under it); (b)
    kanbyte.env is the settings file tier where overrides persist; (c) prompt files
    are saved at `<project_dir>/kanbyte/prompts/<stage>.md`. The wording is the
    builder's call within the pinned facts (the same doctrine as the wizard copy).
    Guidance copy — NO gate (guidance-never-gate); dark-mode correct.

## Batch G — New Brief pre-gating (owner feedback 2026-12-30)

Owner testing feedback (verbatim, live-testing the blank-slate dev instance on
:8000 — project_dir UNSET, board empty, kanbyte.env carries only live_spawn +
opencode keys): "Kanbyte logo should go to homepage if clicked. ifalready on
homepage it should refresh homepage. when clicking "+ New Brief" the error
message needs to be displayed if prject dir has not been set so the user knows
that entering anything into the input boxes is a wasite of time. also grey out
the input bixes and "Create Brief" button to stop users from waisting their
time." (typos "prject"/"waside"/"bixes" = project/waste/boxes.)

THE LOGO HALF lands in the `normalize-brand-name-and-add-logo` change (its
"Header brand mark" territory — design.md D10 there). THE NEW BRIEF HALF lands
HERE (the ticket-creation gate is this change's Req 1; the owner's ruling
settles the design call Req 1 explicitly deferred).

### Batch G grounding (verified at HEAD ae39534)

- **The current New Brief shape is ERROR-ON-ATTEMPT** — `NewBriefDialog.tsx`
  surfaces the 422 prerequisite refusal INLINE only AFTER a submit attempt
  (the `refusal` state :57; the inline message + "Set {label}" link :134-140).
  Its header comment (:36-38) records the settled shape: "Error-on-attempt is
  the settled shape: the trigger stays enabled (a disabled button cannot carry
  a clickable link) and the backend enforces regardless — the dialog never
  pre-judges the server's state." **The owner's 2026-12-30 feedback OVERTURNS
  this** — the owner wants the error shown BEFORE any typing (the form is a
  "waste of time" while project_dir is unset).
- **The data for pre-emptive gating ALREADY rides the Board page** —
  `Board.tsx:64-68`: `essentialConfigIncomplete: boolean` ("true while the
  essential-config subset (`SettingKey::ESSENTIAL` — project_dir…) is
  incomplete", data-driven off the essential set). NewBriefDialog currently
  receives only `onCreated` (:154) — the builder passes the flag down (or a
  prerequisites-aware variant); the plumbing is the builder's call.
- **The ticket-creation gate guards `[ProjectDir]`** (Task C: the `tickets::store`
  guard call) — today the ticket-creation prerequisite set == the essential set
  (project_dir); `essentialConfigIncomplete` is the natural data source. If a
  future non-essential setting declares a ticket prerequisite, the sets diverge
  and the builder extends the source (data-driven).
- **The owner tested blank-slate** — project_dir was UNSET at test time (the
  feedback is real). NOTE: the CURRENT dev instance is NOT blank — the OWNER set
  project_dir = /home/adam/work/kanbyte-workspaces/KAN-1 at 2026-12-30 10:00:33
  during live testing (the overnight smoke's KB-3 workspace was wiped at 09:53)
  — the e2e leg must MANAGE ITS OWN STATE (the
  baseline/restore pattern the landed config-dependencies legs use), NOT assume
  the instance is blank. CAUTION: `live_spawn = true` is seeded — do NOT launch
  agents/runs for this work (the dialog + logo are UI-only; spawn-off).
- **The stale link-target miss (fixed in this amendment)** — Req 1's scenarios
  (:22 prompts door, :27 ticket gate) still said "links to the Agent runtime
  section" — a Batch F ripple its own decision 25 ("stale 'Agent runtime'
  wording corrects") only fixed at :90. Corrected to "the Project section"
  here (the slug is "project" post-Batch-F; non-controversial).

### Batch G decisions

27. **The owner RULED the deferred design call: DISABLED-WITH-REASON
    (pre-emptive), not error-on-attempt alone** — while a ticket-creation
    prerequisite is unset, clicking "+ New Brief" opens the dialog showing an
    explicit error message (naming the prerequisite + a real link to the
    Project section), the form inputs greyed out (disabled), and the Create
    Brief button disabled. The TRIGGER stays clickable (the click is how the
    error is revealed — the owner's words). The old rationale ("a disabled
    button cannot carry a clickable link") is RESOLVED: the link lives in the
    ERROR MESSAGE, outside the disabled controls. Dark-mode correct; the error
    is readable/associated (aria — the builder's call).
28. **Error-on-attempt STAYS as the backstop** — the backend 422 + the inline
    refusal path are UNCHANGED (client-side gating is UX, not security; the
    server enforces regardless). The pre-gating is additive, not a replacement.
29. **Scope — the UNIVERSAL prerequisites guard, NOT project_dir-only** — the
    dialog gates when a TICKET-CREATION PREREQUISITE is unset (today:
    project_dir; data-driven off the prerequisites hook). Rationale: the
    universal-first doctrine has governed this feature throughout (every batch);
    the Board ALREADY carries the data-driven `essentialConfigIncomplete` prop
    (the natural source today); future settings with prerequisites inherit
    automatically. The data plumbing (pass the prop down vs a dedicated
    prerequisites-aware flag) = the builder's call; the OBSERVABLE is pinned.
30. **The stale-state wrinkle (recorded honestly)** — client-side gating uses
    render-time state; if project_dir is set elsewhere (another tab), the dialog
    may gate until a reload. The backend 422 + inline refusal stay the enforcement
    backstop (a stale-unset client still gets the actionable refusal on submit;
    a stale-set client's submit succeeds — the server is the truth). The logo
    refresh (branding D10) gives a manual unstick path. Acceptable for a
    localhost single-user tool.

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

### Batch F points (NEW — adjudicate; THREE briefs consolidated)

- **The browser-first REJECTION** (the owner's preference was browser-first — the
  spec records the verdict + reasoning: NO browser on ANY platform returns an
  absolute path — webkitdirectory shows NAME/relative, showDirectoryPicker shows
  `.name`, File.path removed from Chrome; project_dir NEEDS the absolute path →
  server-side native dialog is the only faithful mechanism). CONFIRM the verdict is
  recorded honestly (tried-then-rejected, not ignored).
- **The CROSS-PLATFORM matrix** (decision 18 — Linux zenity→kdialog→yad ladder;
  macOS osascript; Windows PowerShell FolderBrowserDialog; dispatch via cfg!/OS
  consts; the observable pinned, the ladder/dispatch = builder's call). CONFIRM or
  redirect.
- **The UX shape — blocking + pending + server-side timeout + graceful cancel**
  (decision 19 — the server-side bound is the universal timeout mechanism, since the
  mac/win tools have no built-in timeout) vs the async alternative (new SSE frame /
  poll). The lean is blocking (the orphan wrinkle recorded). CONFIRM or redirect.
- **The scope — BOTH inputs** (dialog + Project section; decision 20) — RESOLVED
  (the owner's second brief confirms the settings-row input; the popup-only flag is
  cleared). CONFIRM.
- **The icon placement + treatment** (decision 21 — adjacent/wrapper, FolderIcon,
  real button + accessible name, dark-mode correct). CONFIRM.
- **The security adjudication** (decision 22 — acceptable for the localhost-only dev
  instance; the local-browsing premise sharpened + stated honestly: faithful when
  browser + server share a host, useless for a remote browser; the degradation
  framing for the reviewer + builder). ADJUDICATE.
- **The failure modes** (decision 23 — each observable pinned, cross-platform; the
  missing-tool ladder ends in graceful degradation; the manual input stays fully
  available — guidance-never-gate). CONFIRM.
- **The Project registry group + move** (decision 25 — project_dir moves Agent
  runtime → Project; the essential-first pinning places it on TOP automatically via
  the LANDED Batch E mechanism; the ripples: refusal slug agent-runtime→project +
  e2e legs, stale wording, pane-description test, GLOSSARY; the wizard has no stale
  naming). CONFIRM or redirect.
- **The Project pane info section** (decision 26 — the pinned facts: project folder /
  docroot, kanbyte.env file tier, prompt files at `<project_dir>/kanbyte/prompts/
  <stage>.md`; builder wording within the facts; guidance not gate; dark-mode
  correct). CONFIRM or redirect.
- **The batch F scope call** — AMEND the still-unpromoted delta (decision 24 — the
  Batch E precedent; the Project group + picker + info box are the same guidance
  surface). CONFIRM or redirect (a new stacked change).

### Batch G points (NEW — adjudicate)

- **The owner's ruling on the deferred design call** (decision 27 —
  DISABLED-WITH-REASON / pre-emptive: the dialog shows the error + greyed inputs
  + disabled Create Brief while the prerequisite is unset; the trigger stays
  clickable; the link lives in the error message, outside the disabled controls)
  OVERTURNS the landed error-on-attempt-only shape. CONFIRM or redirect.
- **Error-on-attempt stays as the backstop** (decision 28 — the backend 422 +
  inline refusal unchanged; client gating is UX, not security). CONFIRM.
- **The scope — UNIVERSAL prerequisites guard** (decision 29 — the dialog gates on
  a ticket-creation prerequisite unset, today project_dir; data-driven; the Board's
  `essentialConfigIncomplete` prop is the natural source) vs project_dir-only. The
  call is UNIVERSAL (universal-first doctrine). CONFIRM or redirect.
- **The stale-state wrinkle** (decision 30 — render-time gating can lag a
  set-in-another-tab; the backend + inline refusal stay the truth; the logo refresh
  is a manual unstick). CONFIRM the honest framing.
- **The stale link-target correction** (design.md §Batch G grounding — Req 1's
  :22/:27 "Agent runtime section" → "Project section"; a Batch F ripple its own
  decision 25 only fixed at :90). CONFIRM (non-controversial).
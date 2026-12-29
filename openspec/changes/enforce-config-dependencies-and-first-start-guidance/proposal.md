# Proposal — enforce-config-dependencies-and-first-start-guidance

## Why

OWNER directive (2026-12-29, verbatim, FIRST): "if project dir isn't set and config for
something that requires the project dir is changed then the UI needs to error and
take the user to the correct config page to set it. don't block the interface from
being viewed but do block config from saving that depends on other config and give
the user a link to the dependant config and tell them they must set it before
dependant config can be saved. there was also a first setup dialogue that was
needed on first use to guide the user to set core dependant config such as project
dir. I've never seen this prompt - is it working? in this prompt/dialogue
box/popup/whatever, you need to make it clear that particular config needs to be
set before the app can be used and set the config directly in the prompt. user can
close the prompt to configure things in the order they like but any setting that
depends on the project dir or another config item must refuse to save with the
message described and to guide the user where to set the dependant config. these
rules are universal across all config and must be followed for current and future
config and dependant config."

OWNER DESIGN REFINEMENT (2026-12-29, verbatim, SECOND — settles the concrete UX):
"thinking behind the first use dialog box is quick essential setup. but if the
user is learning the interface it ought not block them from looking around.
however, no ticket can be made without essential config, and some config depends
on other config. so the design is to allow the user to close the first setup
prompt (and have a warning in the top menu next to settings, a amber ! maybe and
then when clicked user is taken to config that needs filling in), and any action
dependant on config is blocked until the config is filled in. that way the
interface never forces a route, it's user choice to click around to see
interface, but dependant actions are blocked with clear sign posting of how to
resolve"

The refinement adds three things the first directive left open:
1. **PERSISTENT header warning** — an amber "!" indicator next to Settings in the
   top menu, shown while essential config is incomplete; clicking it takes the
   user to the config that needs filling. DISTINCT from the board-load dialog —
   it is the persistent sign-posting that SURVIVES dismissing the dialog.
2. **TICKET-CREATION gating** — "no ticket can be made without essential config":
   ticket creation is a dependent ACTION, blocked (with sign-posting) until
   essential config is set.
3. **SAVES → ACTIONS generalization** — "any action dependant on config is blocked
   until the config is filled in": the blocking extends beyond config SAVES to
   dependent ACTIONS (ticket creation named; agent spawn/Go mapped), each with
   clear sign-posting. Browsing stays FREE — "the interface never forces a route."

OWNER TESTING FEEDBACK (2026-12-29, verbatim, THIRD — dark-mode test of the
landed feature; batch E): "the popup alrtign to essential config the title can't
be read on dark mode, check it. when press x and the ! appears, clicking the !
rings the popup back. in config the essential config needs to be at the top, and
if not set amber text states that is has to be filled in & is essential"

The feedback adds three refinements (folded into this change — the delta is
still UNPROMOTED, so the feature stays coherent for the single promotion):
1. **DIALOG TITLE DARK-MODE LEGIBILITY** — the quick-essential-setup dialog's
   title is unreadable in dark mode (no explicit text color on the h2 → dark-on-
   dark on the floating card). Fix: explicit light/dark color matching the
   sibling-overlay heading convention. The owner tests in DARK mode — every
   guidance surface must be dark-mode correct.
2. **"!" INDICATOR REOPENS THE DIALOG** — clicking the amber "!" brings the
   quick-essential-setup popup BACK (it currently navigates to the settings deep
   link). The reopen clears the persisted dismissal (the manual-dismissal doctrine
   otherwise holds: closing again re-persists; a save never sets the flag). The
   gear → /settings stays (the full-settings route remains reachable).
3. **ESSENTIAL CONFIG AT THE TOP OF SETTINGS + AMBER "ESSENTIAL" STATE** — the
   essential config's group pins to the TOP of the Settings section nav
   (essential-first, data-driven off the essential set — current AND future),
   and an essential setting that is UNSET carries amber (warning-token) text
   stating it is essential and has to be filled in (clears once set).

The concrete today-dependency is `project_dir` → stage prompts: the write doors
(`PUT /api/prompts/{stage}`, `POST /api/prompts/{stage}/restore-default`) already
422 when project_dir is unset (`http/handlers/prompts.rs:60-67
writable_project_dir()`), but the message is RAW — no link, not actionable ("the
project_dir setting is unset — stage prompts live in the project's files"). And the
first-setup guidance the owner expects NEVER reaches a partial-config instance: the
`/setup` redirect fires only while kanbyte.env is MISSING (`first_start.rs`), and
`ensure_first_start()`'s one-shot migration writes kanbyte.env for any instance
carrying db/env settings — so the dev instance (kanbyte.env present, project_dir
unset) is never guided. That is why the owner "never saw this prompt." Ticket
creation (`POST /api/tickets` → `tickets::store`, tickets.rs:120-129) does NOT
check project_dir today — the ticket gate is the NEW owner rule (recorded in
design.md, not a generalization of an existing internal dependency).

## What changes

FULL-STACK — backend dependency mechanism + frontend actionable-error UX + the
essential-config guidance (dialog + persistent indicator) + ticket-creation
gating + wizard copy. **The E-gate (cargo) APPLIES.**

### Backend — the universal dependency mechanism (design.md §Mechanism)

1. **Declarative `prerequisites()` accessor on `SettingKey`** (`domain/settings.rs`)
   — a registry field, data-driven like every other accessor (group/label/
   description/validation/takes_effect); a new setting declares its prerequisites
   there and inherits enforcement with no per-item wiring. (Today no setting→
   setting pair declares one — the only hard dependency is endpoint→setting; the
   field is the universality hook for current AND future config.)
2. **A shared guard helper** — takes the required keys, resolves each through
   `SettingsService::resolve`, and on any unset prerequisite returns the UNIFIED
   actionable refusal (422 + structured body: message + the prerequisite's
   key/label/section).
3. **`SettingsService::set()` calls the guard** with `key.prerequisites()` before
   writing — enforcement is automatic for every saved item.
4. **The prompts write doors generalize**: `prompts.rs::writable_project_dir()`
   becomes a guard call for `[ProjectDir]` — the hardcoded 422 is replaced by the
   same actionable refusal the settings path emits (one mechanism, every surface).
5. **Ticket creation is gated** (`tickets::store`): the create door calls the
   guard for `[ProjectDir]` BEFORE creating the Brief — the NEW owner rule ("no
   ticket can be made without essential config"). The fail-soft `live_spawn`
   spawn that follows creation is UNCHANGED (agent readiness stays owned by the
   live_spawn gate).

### Frontend — actionable-error UX + sign-posting (design.md §Wire + §Sign-posting)

6. `performActionDetailed` exposes the structured prerequisite data (not just the
   message); `extractErrorMessage`'s top-level `message` read is UNCHANGED.
7. The per-field red indicator (`SaveStatus`) + the shared toast render the
   message + a LINK to the prerequisite's config (the settings section deep link
   `/settings?section={slug}` — landed, main spec "URL-addressable settings
   sections"). Applies to Settings rows AND the Prompts section (both save
   dependent config through the same path).
8. **Ticket-creation sign-posting**: the New Brief action refuses / sign-posts
   while essential config is unset (disabled-with-reason vs error-on-attempt is
   the design's call; the OBSERVABLE is the block + the sign-post + browsing
   stays free).

### Essential-config guidance (design.md §Guidance + §Indicator)

9. **A dismissible quick-essential-setup dialog on the board's load** when
   project_dir is unset — closeable (browsing stays free), stating the config
   must be set before dependent actions can be used, and letting the user set
   project_dir DIRECTLY (one PUT). This is what reaches the partial-config
   instance (the owner's shape) the `/setup` redirect never reaches.
10. **A persistent amber "!" header indicator** next to Settings (the gear,
    right-aligned header group) while essential config is incomplete — clicking
    it REOPENS the quick-essential-setup dialog (clearing the persisted
    dismissal; closing again re-persists). The design-system warning token
    (amber); the exact glyph/treatment is the design's call ("a amber ! maybe").
    It SURVIVES dismissing the dialog and disappears once project_dir is set.
    Header order stays pinned (additive control, no reorder). The gear → /settings
    stays (the full-settings route remains reachable).
11. **The /setup wizard's copy** states the same ("must be set before dependent
    actions can be used"; board stays viewable) while keeping the min-set
    collection + skip (behaviour unchanged; `setup-project-dir` already collects
    it at step 1).

### Batch E refinements — dark-mode legibility + dialog reopen + Settings prominence (design.md §Batch E)

12. **Dialog title dark-mode legibility**: the quick-essential-setup dialog's
    title carries an explicit light/dark text color (matching the sibling-overlay
    heading convention — ConfirmPopup's `text-zinc-700 dark:text-zinc-200`
    family), legible on the dark floating card; light mode unchanged.
13. **"!" indicator reopens the dialog**: the indicator's click clears the
    persisted dismissal + reopens the dialog (mechanism the builder's call —
    lifted state vs imperative handle vs a reopen signal); the accessible name
    matches the reopen action. The dismissal doctrine otherwise holds.
14. **Essential-config prominence in Settings**: the group carrying essential
    settings (Agent runtime today) pins to the TOP of the section nav
    (essential-first — structural, data-driven off `SettingKey::ESSENTIAL`,
    future-proof; the Prompts-before-Developer invariant unchanged), and an
    UNSET essential setting carries amber (warning-token) text stating it is
    essential and has to be filled in (clears once set; dark-mode correct). The
    settings listing exposes which settings are essential (additive field —
    builder's call).

### Reconciliation (design.md §Reconciliation — SUPERSESSION recorded)

The owner's "no ticket can be made without essential config" SUPERSEDES the
landed "writing a brief needs no agent config" (`first_start.rs:9` + the archived
add-file-driven-config soft-gate rationale). The reconciled reading of "the board
is NEVER hard-gated": **the interface never forces a route — browsing/viewing is
ALWAYS free; only config-DEPENDENT actions + saves block, each with clear
sign-posting.** The dialog + indicator are GUIDANCE (dismissible / persistent
sign-post), not gates. Under ADDED-only stacking the main-spec pin (settings spec
:153) is NOT modified — the supersession is recorded here + in design.md, and the
main-spec language is FLAGGED for the promotion pass (annotate "never hard-gated"
as "browsing free; dependent actions gated").

## Vehicle — NEW ADDED-only change (batch E AMENDS it in place)

A NEW concern (no existing change owns it). THREE ADDED requirements on the
`settings` capability (precedent: `surface-model-retrieval-failures` ADDED to
`settings`). ADDED-only stacking preserved (main untouched — the requirements ADD
to the capability, they do not MODIFY the existing "First-start onboarding" or
"project_dir" requirements). NO dependency on unpromoted changes: the prompts
write doors are landed code, the first-start onboarding pin is in main (settings
spec :151), and the `?section=` deep links are in main. Promotion remains
owner-gated — it rides the same pass, no ordering constraint against FOURTH/FIFTH
(different requirements; no conflict with the F1 correction round).

**Batch E scope call — AMEND this (still-UNPROMOTED) delta, NOT a new stacked
change.** Rationale: the "!"-reopen refinement DIRECTLY contradicts this delta's
indicator scenario (click → settings deep link); a new stacked change would leave
two ADDED-only deltas promoting CONTRADICTORY pins. The dialog-title + Settings-
prominence refinements belong to the same guidance feature. The delta is unpromoted
(the owner's promotion gate hasn't run), so amending in place keeps the feature
coherent for the single promotion — the same doctrine as the F1 correction round
(in-place edits to unpromoted deltas) and the cycle-2 owner-refinement fold-in.
The implementation has landed (`309ea74`); the batch-E amendment rides the
follow-up build.

## Impact

- Affected spec: `settings` (THREE ADDED requirements + 16 scenarios).
- Affected code: `src/domain/settings.rs` (prerequisites() accessor; the
  `ESSENTIAL` set hook landed — `SettingKey::ESSENTIAL` = `[ProjectDir]`),
  `src/application/settings.rs` (set() guard call; the settings listing may
  expose an additive `essential` flag — builder's call),
  `src/http/handlers/prompts.rs` (guard call replacing the hardcoded 422),
  `src/http/handlers/tickets.rs` (store() guard call — ticket-creation gating),
  `resources/js/lib/boardActions.ts` (structured exposure),
  `resources/js/pages/Settings.tsx` (SaveStatus link; BATCH E: essential-first
  nav pinning + the amber essential note),
  `resources/js/pages/Board.tsx` (guidance dialog + amber header indicator;
  BATCH E: the indicator's click reopens the dialog),
  `resources/js/components/board/EssentialSetupDialog.tsx` (BATCH E: the title's
  dark-mode text color + the reopen/dismiss-clear interaction),
  `resources/js/components/board/NewBriefDialog.tsx` (ticket-creation sign-post),
  `resources/js/pages/Setup.tsx` (copy).
- **E-gate (cargo) APPLIES** (full-stack): cargo test / clippy / fmt + the existing
  feature tests green; NEW feature tests for the guard + the prompts-door refusal
  + the ticket-creation gate (+ the essential-flag exposure if the listing grows
  one). BATCH E is frontend-led (title color, reopen, nav ordering, amber note) —
  npm build + Playwright apply; cargo only if the listing exposes the essential
  flag.
- GLOSSARY: THREE new entries (Config dependency; Essential config; First-start
  guidance) — ADD-ONLY.
- api-parity: the 422 error body gains ADDITIVE structured fields (the top-level
  `message` is unchanged); `POST /api/tickets` gains a prerequisite refusal (422);
  the settings listing may gain an additive `essential` flag — additive, legal.
- e2e: NEW additive legs (the prompts-door actionable refusal + link, the guidance
  dialog, the amber indicator, the ticket-creation gate + sign-post, the wizard
  copy, the prerequisite-set lift; BATCH E: the dialog title's dark-mode
  legibility, the "!"-reopen + dismissal-clear interaction, the essential-first
  nav ordering, the amber essential note). Spawn-off safe (the dialog + indicator
  are UI-only; no agents). The existing pin (settings.spec.ts:1166 the refusal
  toast contains 'project_dir') SURVIVES (the new message names project_dir).
- The owner tests in DARK mode — every batch-E surface is dark-mode correct.
- No endpoint add/remove; no scope/event/wire-shape change beyond the additive
  error fields (+ the additive essential flag); the interface never forces a
  route — browsing stays free, only dependent actions + saves block (the
  reconciled reading of "never hard-gated").
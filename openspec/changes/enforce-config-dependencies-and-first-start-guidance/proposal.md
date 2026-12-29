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
    it takes the user to the config that needs filling (`/settings?section=
    agent-runtime`). The design-system warning token (amber); the exact
    glyph/treatment is the design's call ("a amber ! maybe"). It SURVIVES
    dismissing the dialog and disappears once project_dir is set. Header order
    stays pinned (additive control, no reorder).
11. **The /setup wizard's copy** states the same ("must be set before dependent
    actions can be used"; board stays viewable) while keeping the min-set
    collection + skip (behaviour unchanged; `setup-project-dir` already collects
    it at step 1).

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

## Vehicle — NEW ADDED-only change

A NEW concern (no existing change owns it). TWO ADDED requirements on the
`settings` capability (precedent: `surface-model-retrieval-failures` ADDED to
`settings`). ADDED-only stacking preserved (main untouched — the requirements ADD
to the capability, they do not MODIFY the existing "First-start onboarding" or
"project_dir" requirements). NO dependency on unpromoted changes: the prompts
write doors are landed code, the first-start onboarding pin is in main (settings
spec :151), and the `?section=` deep links are in main. Promotion remains
owner-gated — it rides the same pass, no ordering constraint against FOURTH/FIFTH
(different requirements; no conflict with the F1 correction round).

## Impact

- Affected spec: `settings` (TWO ADDED requirements + 12 scenarios).
- Affected code: `src/domain/settings.rs` (prerequisites() accessor),
  `src/application/settings.rs` (set() guard call), `src/http/handlers/prompts.rs`
  (guard call replacing the hardcoded 422), `src/http/handlers/tickets.rs` (store()
  guard call — ticket-creation gating), `resources/js/lib/boardActions.ts`
  (structured exposure), `resources/js/pages/Settings.tsx` (SaveStatus link),
  `resources/js/pages/Board.tsx` (guidance dialog + amber header indicator),
  `resources/js/components/board/NewBriefDialog.tsx` (ticket-creation sign-post),
  `resources/js/pages/Setup.tsx` (copy).
- **E-gate (cargo) APPLIES** (full-stack): cargo test / clippy / fmt + the existing
  feature tests green; NEW feature tests for the guard + the prompts-door refusal
  + the ticket-creation gate.
- GLOSSARY: THREE new entries (Config dependency; Essential config; First-start
  guidance) — ADD-ONLY.
- api-parity: the 422 error body gains ADDITIVE structured fields (the top-level
  `message` is unchanged); `POST /api/tickets` gains a prerequisite refusal (422)
  — additive, legal.
- e2e: NEW additive legs (the prompts-door actionable refusal + link, the guidance
  dialog, the amber indicator, the ticket-creation gate + sign-post, the wizard
  copy, the prerequisite-set lift). Spawn-off safe (the dialog + indicator are
  UI-only; no agents). The existing pin (settings.spec.ts:1166 the refusal toast
  contains 'project_dir') SURVIVES (the new message names project_dir).
- No endpoint add/remove; no scope/event/wire-shape change beyond the additive
  error fields; the interface never forces a route — browsing stays free, only
  dependent actions + saves block (the reconciled reading of "never hard-gated").
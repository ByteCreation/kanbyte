# Design — establish-design-system-and-ui-consistency

Owner design-system directive (2026-12-27). This design covers the component
inventory (D1), the token/colour system (D2), destructive consistency (D3),
switches (D4), the save colour (D5), theming (D6), the packaging decision (D7),
the scope boundary (D8), the HCI-heuristic mapping (the owner's explicit ask),
and the forks for reviewer adjudication. Grounded against the current tree
(HEAD `ff3d5b1`; the stage-models implementation landing on top).

## The current state (audit — read-verified)

**Stack.** Tailwind v4 (`@tailwindcss/vite` ^4.3.3) — CSS-FIRST config.
`resources/css/app.css`: `@import 'tailwindcss';` + an `@theme { ... }` block
(THE design-token location — currently ONLY fonts: `--font-sans`, `--font-serif`)
+ `@custom-variant dark (&:where(.dark, .dark *))` (CLASS-based dark mode —
`dark:` keys off a `.dark` class on `<html>`, applied by `lib/theme`, not the OS
media query). Dark mode is wired via `dark:` variants throughout.

**Components** (`resources/js/components/board/`): ActionButton, ActionToasts,
AgentAvatar, AssignControl, BoardColumn, DeleteControl, HistoryDropdown, icons,
LaunchControl, NewBriefDialog, PromptDialog, TagFilter, TicketCard, TodoRow.
**Pages**: Board.tsx (191), Settings.tsx (1730), Setup.tsx (462), Error.tsx
(21).

**What exists vs what's missing (verified):**

- **NO shared Button component** — only `ActionButton.tsx` (a direct-action
  control: one click → one parity-endpoint call → reload; HAS a partial tone
  system `default | green | red`). Most buttons across pages are AD-HOC
  className strings (the class survey: Settings.tsx 116 `className=` sites,
  Setup.tsx 54, TodoRow 44, LaunchControl 21, HistoryDropdown 19, NewBriefDialog
  10, DeleteControl 10, Board 9, PromptDialog 8 …).
- **DESTRUCTIVE red is INCONSISTENT — THREE treatments**: solid `bg-red-600
  text-white` (DeleteControl confirm :91, Settings DestructiveConfirm :234,
  AgentRemove confirm :641), outline/ghost `border-red-300 text-red-600`
  (ActionButton red variant), icon `text-red-500` (DeleteControl trigger :66),
  text `text-red-600` (AgentRemove trigger :658). The owner wants ONE
  consistent destructive treatment.
- **THREE confirmation FORMS for destructive acts** (beyond the colour
  inconsistency): the board red-X popup (DeleteControl — its own inline popup),
  the Settings `DestructiveConfirm` popup (Restore default, Clear override —
  page-local, mirrors DeleteControl), and the AgentRemove INLINE two-step
  (Settings :634-664 — a "Remove" trigger that swaps to inline "Confirm remove"
  + "Cancel", NOT a popup). The owner's "warning dialogs when clicked" wants
  ONE consistent dialog; the inline AgentRemove form is the outlier.
- **NO Switch component** — boolean settings (e.g. `live_spawn`) render as a
  true/false SELECT (`Settings.tsx:117` `selectOptionsFor` → `['true','false']`);
  the theme toggle is an `aria-pressed` icon button (Board :143-152, Settings
  :1498-1508). The owner wants on/off → switches (BOOLEAN settings — the theme
  toggle KEEPS its icon button per the owner's D4b ruling; see D4b below).
- **BUTTON CLASS VARIETY (de facto language, ad-hoc)**: icon buttons
  `inline-flex h-7 w-7 ... rounded text-zinc-500 hover:bg-zinc-100 dark:...`;
  primary `rounded bg-zinc-900 px-3 py-1 text-sm font-medium text-white
  hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900`; bordered inputs/
  selects `rounded border border-zinc-300 bg-white px-2 py-1 text-sm
  dark:border-zinc-700 dark:bg-zinc-900` in ad-hoc widths (w-40/44/48/56/64);
  badges `rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold
  uppercase`; cards `rounded-lg border border-zinc-200 bg-white
  dark:border-zinc-800 dark:bg-zinc-900`.
- **DE FACTO palette**: zinc (neutral) + red (destructive, inconsistent) +
  green (go/green-light) + amber (warnings — Setup banners, Live "Reconnecting")
  + the brand is monochrome. NO semantic colour system yet (no distinct
  primary/success/warning/info beyond the ad-hoc destructive-red).
- **Error.tsx has NO dark theme** — hardcoded hex `text-[#1b1b18]` /
  `text-[#706f6c]` / `bg-white`, NO `dark:` variants (an R3 gap — the error
  page is light-only today).
- **Focus-visible rings are inconsistent** — the sticky save bar has
  `focus-visible:outline focus-visible:outline-2 ...` (Settings :1720); most
  other controls do NOT. A consistent focus treatment is part of the system.

## D1 — Component inventory

**Introduce a small shared `ui/` component set** (`resources/js/components/ui/`
— a NEW directory; the existing `board/` components stay, they ADOPT the
primitives). NOT a full headless library (no Radix/shadcn — keep it
dependency-light, Tailwind + React primitives, matching the codebase's
no-UI-library stance). The components:

| Component | What it standardizes | Variants / props |
|---|---|---|
| **Button** | the presentational button primitive (ALL buttons adopt its styling) | variants: `primary` (save/CTA), `secondary` (neutral outline), `destructive` (red), `ghost` (text/icon, no border), `success`? (go — see D2); sizes `sm`/`md`; `disabled`, `pending` (loading label), optional icon |
| **Switch** | the on/off control | `role="switch"`, `aria-checked`, keyboard (Space/Enter), accessible label, both themes; optional icon |
| **TextInput / TextArea** | consistent input border/bg/focus/disabled/error states | both themes; error state (new — not used today) |
| **SelectInput** | consistent select styling + focus | both themes |
| **ConfirmPopup** | the ONE destructive-confirmation pattern (heading + what-destroyed + no-undo + Cancel + destructive confirm) | replaces the THREE forms (DeleteControl popup, Settings DestructiveConfirm, AgentRemove inline); dismiss = no call/no event (the existing doctrine) |
| **Badge** | the source/status badge (rounded, uppercase, tiny) | tone variants (source `project`/`default`, etc.) |
| **Card** | the card/container (rounded-lg border bg-white dark:…) | — |
| **Toast** (standardize existing) | ActionToasts already shares one channel; standardize its visual treatment | — |

**Behavioral wrappers keep their behaviour, adopt the visuals.** `ActionButton`
(one click → parity endpoint → reload) keeps its endpoint logic but renders via
the Button primitive's `secondary`/`destructive` variant (its `green` tone maps
to `success`; its `red` tone to `destructive`). The dialogs (NewBriefDialog,
PromptDialog) keep their form logic but adopt the ConfirmPopup/Dialog shell +
Button primitives. The `ui/` components are PRESENTATIONAL (no endpoint logic);
behaviour stays in the wrappers/pages (thin-client decision 9 — the server is
the source of truth).

**"Common elements not yet used" (R1) that enter the system:**
- **Switch** (R6 — new).
- **A Button primitive** (new — the de facto ad-hoc classes consolidate).
- **Loading/pending states** (standardize — ActionButton's `pendingLabel`
  pattern becomes a Button prop; every async button shows a pending state).
- **Disabled states** (standardize — consistent `disabled:opacity` treatment).
- **Focus-visible rings** (standardize — the save bar's treatment becomes the
  system-wide focus ring).
- **Input error/validation states** (new — inputs can show an error state;
  settings today shows validation as metadata, not on the input).
- (Optional, flagged) **Tooltip** — native `title` attributes are used today; a
  styled Tooltip component is a candidate but NOT required (native titles are
  accessible; a styled tooltip is polish). Reviewer/builder may defer.

**How much to replace**: a token + variant system the existing components
ADOPT (not a rewrite). Each page/component swaps its ad-hoc className strings
for the primitives + tokens. The mechanical sweep is uniform (find ad-hoc class
→ replace with `<Button variant=…>` / token classes).

## D2 — Token / colour system

**Semantic colour tokens in the `@theme` block** (`resources/css/app.css`).
Tailwind v4 CSS-first: define the semantic roles as theme colours, each with
explicit light + dark values (via `dark:` variants or CSS custom properties
that flip under `.dark` — the exact mechanism is the builder's; the CONTRACT is
that every token has both themes + every element consumes tokens, no ad-hoc
hex). The roles:

| Role | Proposed (light) | Proposed (dark) | Used for | HCI basis |
|---|---|---|---|---|
| **Neutral base** | zinc scale (preserved) | zinc scale | text, borders, backgrounds | H8 (minimal — colour is reserved for meaning, not decoration) |
| **Primary** (save/CTA) | blue-600 family | blue-500 family | Save, Create Brief, Add agent, Flush (CTAs) | H4 (blue = primary-action convention), H1 (the primary action is visually prominent) |
| **Danger / destructive** | red-600 (solid fills) / red-600 text (triggers) | red-500 / red-400 | destructive confirms + triggers | H2/H6 (red = universal danger colour) |
| **Success / go** | green-600 | green-500 | Green light, go (PRESERVED — already semantic) | H2/H6 (green = universal go colour) |
| **Warning** | amber-500/600 | amber-400 | warnings, "Reconnecting…" (PRESERVED) | H2/H6 (amber = universal caution) |
| **Info** | sky-600 | sky-500 | informational states (least used) | H6 |

**The exact hues are tunable** (reviewer/builder); the CONTRACT is: the
semantic ROLES exist, each has both themes, primary ≠ destructive ≠ neutral
(distinct), and the de facto zinc neutral base is PRESERVED (no reason to
change it — H8 minimalism). The proposal above is a deliberate, HCI-justified
starting point: **blue for save/primary** (the owner wants "an appropriate
colour" for save — blue is the conventional primary-action colour, distinct
from the danger-red + go-green already in the app), keeping the app's
monochrome zinc as the neutral canvas so colour carries MEANING (H8).

**Why blue for primary (and not green):** green is ALREADY semantic in this app
(Green light / go — `ActionButton`'s `green` tone, LaunchControl). Making save
green would collide "persist edits" with "trigger pipeline". Blue (save/CTA) vs
green (go/advance) vs red (destroy) vs amber (warning) is a clean, distinct
semantic map (H6 recognition). The "New Brief" CTA + Save + Add-agent + Flush
become primary-blue; Green light stays success-green; destructive stays red.

## D3 — Destructive consistency + universal confirmation (R4)

**ONE destructive treatment** across ALL destructive controls: the Button
`destructive` variant (one red scale — solid `bg-red-600`/`dark:bg-red-500` for
the committed confirm act; the red text/ghost treatment for triggers). "All
destructive buttons look the same" = ONE consistent red family + shape language
(the confirm button is solid red everywhere; triggers share the red family per
their context shape — an icon X vs a text button can't be pixel-identical, but
they share the colour + the destructive semantics).

**EVERY destructive button gets a warning dialog** before acting (extend the
binding destructive-confirm doctrine's COVERAGE). Current destructive surfaces
(audit): board red-X delete (popup ✓), Restore default (popup ✓), Clear
override (popup ✓), **Agent Remove — hard delete (inline two-step — the
outlier)**. The AgentRemove inline form unifies into the ConfirmPopup pattern
(the owner's "warning dialogs when clicked" — one dialog everywhere). The
dialog content contract (the existing doctrine): what-will-be-destroyed + that
kanbyte offers no in-app undo + Cancel; dismissing (Cancel/outside/Escape) makes
NO call and emits NO event.

**Unify the THREE confirmation forms** into the ONE `ConfirmPopup` component:
DeleteControl (board), Settings DestructiveConfirm (Restore/Clear), AgentRemove
(inline) ALL adopt it. This is a concrete consistency win (H4) + reduces three
duplicated popup implementations to one.

## D4 — On/off → switches (R6)

**D4a (core — certain): boolean settings → Switch.** The `selectOptionsFor`
boolean branch (`Settings.tsx:117` → `['true','false']`) is REPLACED by a
Switch control for `type === 'boolean'` items (e.g. `live_spawn`). The Switch:
`role="switch"`, `aria-checked` = the boolean, keyboard-operable (Space/Enter),
accessible label, both themes. The SETTING is unchanged (same key, same
`PUT /api/settings/{key}` on Save — only the CONTROL changes, from a select to
a switch). This requires MODIFIED "Settings row layout" (which pins "booleans
stay selects") + "Draft-then-save editing" (control vocabulary).

**The `live_spawn` gate caution:** the switch RENDERS the gate's state — it
must NOT imply flipping it, auto-toggle, or change the gate's default (false).
The owner flips it deliberately (the standing rule: the gate stays unflipped
unless the owner directs). The switch is a clearer control for the SAME setting.

**D4b (RESOLVED — owner's SECOND ruling): the theme toggle KEEPS the icon
button.** History of the two rulings: (1) the fork was flagged — convert-to-
Switch (recommended, consistency: "consistant" ×4; the coordinator's D4) vs
keep the iconic sun/moon button (a mode picker, a strong web convention); the
owner ruled **CONVERT** (2026-12-27, he had final say) and the package shipped
with both theme toggles converted to Switches (`a7bddbf`). (2) The owner TESTED
the result and **REVERSED** (2026-12-27), verbatim: "theme button in the top nav
needs to be chnaged back to what it was before." The reviewer's adjudication
pre-specified this exact fallback: "IF the owner rules 'keep the icon toggle',
the two theme MODIFIEDs (board-ui + settings) drop and the switch requirement
scopes to booleans only."

**Resolution: the icon toggle is the standing pattern; the switch requirement
scopes to BOOLEAN settings only.** BOTH theme controls revert — the settings
quick-access control explicitly MIRRORS the board's contract (the requirement's
own title), so reverting only the board would break the mirror. The revert
restores the pre-`a7bddbf` state (the exact code contract is in tasks.md §9):
a real `<button type="button">` with SunIcon/MoonIcon (the icon shows the
TARGET — sun → light, moon → dark), conditional `aria-label`/`title` ('Switch
to light theme' / 'Switch to dark theme'), `aria-pressed={isDark}` (aria-pressed
IS the dark state — the main board-ui spec's assistive-tech wording), and the
optimistic `PUT /api/settings/theme` via `lib/theme` (revert + toast on
failure). Settings keeps `data-testid="settings-theme-toggle"`. The icon-button
may consume the token system's icon-button treatment if one exists (class-swap
discipline); the BEHAVIOR + a11y contract is what returns. The Appearance pane's
theme ROW is untouched (choice-type select, never a switch). The Switch component
STAYS for boolean rows (D4a unaffected).

Note: the consistency argument that drove CONVERT (binary control → switch) is
SUPERSEDED by the owner's explicit aesthetic/UX ruling — the owner IS the final
authority on this fork (both rulings were his). This is a UX ruling, not a spec
error: the package shipped exactly as green-lit; the owner tested and preferred
the icon toggle.

## D5 — Save / primary colour (R5)

The sticky save bar's Save button + ALL primary/CTA buttons (Save, Create Brief,
New Brief trigger, Add agent, Flush config cache, the Prompts pane Save) render
in the PRIMARY colour (D2 — proposed blue), distinct from destructive + neutral,
CONSISTENT across every section. Currently monochrome `bg-zinc-900`. This is the
owner's "save should be an appropriate colour" — a deliberate primary colour,
not the neutral default. The Cancel button stays neutral/ghost (secondary).

## D6 — Theming (R3)

Every new/changed element has explicit light + dark values (the `dark:` variant
system — `@custom-variant dark (&:where(.dark, .dark *))`, class-based). The
semantic tokens each carry both themes (D2). **The Error.tsx fix:** the error
page's hardcoded hex (`#1b1b18`/`#706f6c`, no dark variants) is brought into the
token system (light + dark). Every component in the `ui/` set has both themes.
The audit: verify no element is light-only after the sweep (the Error page was
the known gap).

## D7 — Packaging: ONE change (recommendation) + the split alternative

**RECOMMENDATION: ONE change** (design system + all application):
1. The owner's directive reads as ONE coherent outcome ("produce this style"
   across all UI elements) — he thinks of it as one thing.
2. The design system is only meaningful ONCE APPLIED — a "foundation" change
   (tokens + components, no applied pixels) delivers NOTHING the owner can see;
   his test is visual. Foundation + application in ONE change = a visible,
   reviewable outcome.
3. The builder has handled 18-path changes (stage-models); this is bigger
   (~25-30 paths) but MORE MECHANICAL (a uniform class-swap: find ad-hoc class →
   replace with primitive/token), not more logic-dense.
4. ONE review cycle + ONE promotion slot; the HCI mapping + destructive
   consistency + switches are cross-cutting (splitting would scatter them).

**Alternative (recorded): a foundation + application split** — e.g. change 1 =
"design-system foundation" (tokens + `ui/` components, no page changes), change
2+ = "apply across pages/components". Defensible IF the reviewer judges the
surface too large for one reviewable change. The mechanical class-swap is
trivial once the components exist. But the split's foundation change has no
visible outcome (the owner can't see it), which argues against it. **Do NOT
silently pick — resolved here: ONE (recommended), split recorded as fallback.**

## D8 — Scope boundary: presentation, NOT behaviour

The owner's ask is visual/UX (style, consistency, switches, dialogs) — NOT new
features. **Keep it presentation-focused:**
- The switch for `live_spawn` RENDERS/sets the EXISTING setting (same endpoint,
  same semantics — only the control changes).
- The destructive dialogs are the EXISTING doctrine (this extends visual
  consistency + coverage to ALL destructive surfaces + unifies the three forms —
  not new behaviour).
- The save/primary colour is a visual change (same Save action).
- **Any behavioural change is scope creep — FLAG, don't absorb.** (E.g. if a
  component refactor would change WHEN an action fires or WHAT it sends, stop +
  flag.) The E-gate is OUT (no surface change — verified: no endpoint/wire/
  scope/event changes; no new routes).

## D9 — Disabled-state legibility (post-landing owner feedback, 2026-12-27)

**Owner report (verbatim):** "I cnanot see a save button in setting at all now,
and nothing will save." (dark theme.)

**Diagnosis (coordinator, headless against live dev :8000 — screenshot + flow
test):** the served app is FUNCTIONALLY correct — the sticky action bar renders
unconditionally on every section (sticky bottom-0, in-viewport); the Save button
renders; the full edit → Save-enabled → PUT → persist-reload flow works
end-to-end. The disabled-until-`hasChanges` behaviour is PRE-EXISTING (the old
button carried `disabled={saving || !hasChanges}` at `b26201b`) — NOT a
design-system regression. BUT the screenshot exposed a VISUAL legibility
regression the design system introduced in DARK mode: the disabled primary Save
renders **blue-500 @ opacity-50 over the zinc-900/95 bar** — a dim blue that
reads as near-absent on a dark background at a glance. The PRE-design-system
disabled Save was `dark:bg-zinc-100` @ 50% (a light-gray fill) — clearly
legible on the dark bar. Because settings are draft-then-save (edits persist
only on Save), a missed Save = "nothing will save". (Light mode: blue-500@50%
over white/95 is more legible, but the same fix covers BOTH themes.)

**Resolution (reviewer-adjudicated, 2026-12-27): mechanism (a) via (c)'s token
vehicle — a DEDICATED muted disabled fill at FULL OPACITY.** A `primary-disabled`
token (muted blue, explicit light + dark values) REPLACES `disabled:opacity-50`
for the primary variant. The crux is FULL opacity — it eliminates the
transparency blend that made the button read as absent on the dark bar, while the
muted fill still clearly signals "disabled" (H1 visibility + H6 recognition).
**Mechanism (b) — raising opacity — is REJECTED:** a weaker partial fix (still
opacity-blended, still dim on dark), and scoping it to primary alone would
fracture the one-disabled-treatment consistency. Apply as the SYSTEM-WIDE Button
disabled treatment (the opacity-50 problem affects every saturated variant on
dark); the primary Save is the MANDATORY, verified fix (task 9.6 pins it in BOTH
themes — keep it an e2e/component assertion, e.g. the disabled Save's computed
background differs from the bar background in dark mode). The builder balances
two constraints: the muted fill must stay clearly distinguishable from the
enabled primary (state visibility) AND legible against the bar in each theme.

This is a design detail under the EXISTING "One component system" requirement
(which already pins "pending/disabled states") — NO requirement-text change. It
folds into the SAME correction round as the D4b reversal (design.md D4b + tasks
§9): the builder implements BOTH the theme-toggle revert AND the disabled-Save
legibility fix in one cycle.

## The HCI-heuristic mapping (the owner's explicit ask — ON RECORD)

The visual style is grounded in **Nielsen's 10 usability heuristics**. The
mapping (which heuristic drives which decision) — the owner wants the reasoning
on record, not just the outcome:

| Decision | Heuristic(s) | Why |
|---|---|---|
| One button system, one destructive treatment, consistent spacing/type/radius/focus | **H4 Consistency & standards** | the owner's core ask ("all destructive buttons look the same", "consistant" ×4) |
| Semantic colour (red=danger, green=go, amber=warning, blue=primary) | **H2 Match system ↔ real world**, **H6 Recognition** | universal safety/action colours — users recognize them instantly |
| Destructive confirmation dialogs (what-destroyed + no-undo + Cancel) | **H5 Error prevention**, **H3 User control & freedom**, **H9 Recover from errors** | prevents accidental destruction; Cancel/dismiss = freedom; honest about undo |
| Live indicator, toasts, loading/pending/disabled states, switch on/off visibility | **H1 Visibility of system status** | the user always sees what's happening |
| Clear labels ("Agent" beside selectors), icons with labels, accessible switch labels | **H6 Recognition rather than recall** | nothing relies on the user's memory |
| "Beautiful", remove ad-hoc clutter, coherent token system | **H8 Aesthetic & minimalist design** | the owner's ask; only relevant elements, no decorative noise |
| Switch for on/off controls | **H4 Consistency**, **H1 Status visibility**, **H3 Control** | binary controls look the same; on/off is instantly visible; clear reversibility |
| Save/primary colour deliberate + prominent | **H4 Standards** (blue=primary convention), **H1 Visibility** | the primary action is recognizable + prominent |
| Both themes for every element (Error.tsx fix) | **H1 Visibility**, **H8 Aesthetic** | status/colour readable + beautiful in BOTH themes |
| Unified ConfirmPopup pattern (three forms → one) | **H4 Consistency**, **H5 Error prevention** | one confirmation experience everywhere |
| Disabled states never read as absent (legible in BOTH themes — the disabled Save) | **H1 Visibility of system status**, **H6 Recognition** | a disabled control must still be recognized as present; a dim fill that reads as absent violates visibility |

The spec requirement "HCI-grounded visual style" cites this mapping; design.md
is the authoritative record.

## Resolved decisions (recommendations for reviewer adjudication)

1. **D7 = ONE change** (design system + application) — the owner thinks of it as
   one thing; the foundation-only change has no visible outcome. Split recorded
   as fallback.
2. **D1 = a small `ui/` component set** (Button, Switch, TextInput/TextArea,
   SelectInput, ConfirmPopup, Badge, Card + standardized Toast) — NOT a full
   headless library; existing components ADOPT the primitives (behaviour stays).
3. **D2 = semantic tokens** (primary-blue / danger-red / success-green /
   warning-amber / info-sky over the preserved zinc neutral), both themes, exact
   hues tunable.
4. **D3 = ONE destructive treatment + universal dialog + unify the three
   confirmation forms** into ConfirmPopup.
5. **D4a = boolean settings → switches** (core, certain).
6. **D4b = KEEP-ICON-TOGGLE** (owner's SECOND ruling — he ruled CONVERT, tested,
   reversed; the reviewer's pre-specified fallback executes; the switch
   requirement scopes to booleans only; both theme controls revert).
7. **D5 = primary/save colour** (blue, distinct from destructive + neutral).
8. **D8 = presentation-only** (no behaviour change; E-gate OUT).
9. **D9 = disabled-state legibility** (post-landing owner feedback) — the
   disabled primary stays visibly present in BOTH themes (the enabled primary
   stays blue, D5 stands); ONE system-wide Button disabled treatment; the
   reviewer adjudicates the mechanism.

## Open items for the reviewer

- **D4b (theme toggle → switch?)** — RESOLVED TWICE: the owner first ruled
  CONVERT (shipped `a7bddbf`), then TESTED and REVERSED (2026-12-27) — the icon
  toggle returns; the switch requirement scopes to booleans only. The reviewer's
  pre-specified fallback executes. See design D4b.
- **D7 (ONE change vs foundation/application split)** — recommendation ONE; the
  split is recorded. ADJUDICATE if the surface is judged too large.
- **The exact primary hue** (blue proposed) — tunable; the contract is the
  semantic roles + distinctness + both themes. ADJUDICATE if a different hue is
  preferred.
- **The ConfirmPopup unification scope** — unify all three forms (recommended)
  vs keep DeleteControl's popup separate (it's board-anchored). Recommendation:
  unify (one pattern); flagged.
- **Tooltip component** — required or deferred (native `title` is accessible)?
  Recommendation: defer (polish, not core). Flagged.

## Correction round (2026-12-29 — F1): sticky-bar clauses reworked

The owner green-lit the promotion pass (strict order). BEFORE promotions run,
this change's delta carried STALE sticky-bar clauses (recorded in
refine-settings-ux-and-prompt-variables design.md's F1 note) that would
resurrect the sticky Save/Cancel bar over the landed §9/§10 save-behaviour
folds at promotion (MODIFIED replaces wholesale). Correction — delta wording
ONLY; NO code change (the code already carries the landed behaviour):

- settings "Draft-then-save editing" (header KEPT — archive targeting): the
  sticky action bar body + its "presses the sticky Save" / "Cancel discards" /
  "sticky bar is always visible" / "save through the bar" scenarios → the
  landed model: immediate saves (selects/toggles/theme on change, one PUT +
  one `config_changed` per key), ~1s-idle text debounce, the bar REMOVED,
  outcomes reporting per-field with the §10 lifecycle (green fades ~3s; red
  persists until the next save), Clear override immediate behind its
  confirmation; the booleans-render-as-switches contribution is PRESERVED.
  The corrected body aligns with (and at promotion supersedes cleanly)
  refine-settings-ux-and-prompt-variables' folded version of the same
  requirement — no resurrection, no contradiction.
- design-system "Primary action colour": the body's "Save" example + the
  scenario's "sticky save bar" clause → the surviving primary CTAs (Create
  Brief, the New Brief trigger, Add agent, Flush config cache, Complete
  setup) — the GLOSSARY "Design system" supersession note already records
  the sticky Save + Prompts pane Save examples as historical.

Requirement headers UNCHANGED (archive targeting); ADDED-only stacking
preserved (the design-system capability requirements remain ADDED against
main); this change stays FIFTH in the promotion order. Verified against the
landed code: §9 (68c58ef) + §10 (99109db — the fade/persist lifecycle the
corrected body cites).
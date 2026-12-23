# Proposal

## Why

The owner asked for a close "x" button at the TOP-RIGHT of the settings header (behaviour identical to the "← Board" button — navigate back to the board), then added a follow-up: the board's THEME TOGGLE must also be present on /settings where it normally sits (the board header's top-right). Both controls edit the SAME header JSX (`resources/js/pages/Settings.tsx` lines 623–636 — today entirely left-aligned: ← Board button, h1 "Settings", helper span; no right-side element exists).

## What Changes

- **A right-aligned control group (`ml-auto`) in the settings header** holding, in this pinned order (mirroring the board header's theme-then-gear order): the **theme toggle**, then the **close "x" furthest right**.
- **Close "x"**: the project's existing `XIcon` (icons.tsx), a real keyboard-operable `<button>`, `aria-label="Close settings"`, `data-testid="settings-close"`, `onClick={() => router.visit('/')}` — IDENTICAL behaviour to the "← Board" button, which stays in place UNCHANGED (left side: ← Board, h1, helper span all untouched).
- **Theme toggle**: the board's contract reused EXACTLY — `useTheme()` from `lib/theme` (optimistic flip → `PUT /api/settings/theme` → revert + surfaced error on failure), icon shows the TARGET (sun → light, moon → dark), conditional `aria-label`/`title`, `aria-pressed` carries the dark state. Plus `data-testid="settings-theme-toggle"` (new element; the board's own controls are untouched).
- **ZERO API surface delta**: the toggle reuses the EXISTING `PUT /api/settings/theme` endpoint; the close-x is pure client-side routing. No new endpoint/route/scope/event; no registry, wire-type, or backend change.

## Bundle decision (owner's follow-up)

The close-x and the theme toggle are ONE change (`add-settings-header-controls`) — both are settings-header top-right controls editing the same header JSX; splitting them would mean two specs rewriting the same region. The close-x standalone spec was never started, so there is nothing to fold in. This bundles them per the owner's explicit guidance.

## Interpretations (pinned for the reviewer)

- **Icon/glyph**: the existing `XIcon` from `components/board/icons.tsx` — reuse the project's icon vocabulary rather than a raw "×" character (matches the gear's `GearIcon` treatment).
- **aria-label**: "Close settings" — UNIQUE (the ← Board button keeps "Back to the board"; duplicate labels in one header would be an a11y anti-pattern) and it names the action in place. The ← Board button's label/behaviour are unchanged.
- **Order in the group**: theme toggle first, close-x FURTHEST right — mirroring the board header (theme toggle, then the gear furthest right).
- **Coexistence with the Appearance theme row**: the `theme` row in the Appearance pane STAYS (owner's instruction) — the header toggle is ADDITIVE quick-access parity with the board, not a replacement. The row's effective-value display can be briefly stale after a header toggle (it initializes from the page prop; the header toggle does not reload — the board's contract is reused as-is); it refreshes on the next page load. Documented in design D5; flagged for the reviewer.

## Pushback (out of scope, with reasons)

- **Board changes**: NONE — the board header keeps its current controls; this change only ADDS to the settings header.
- **No reload after the header toggle**: reusing the board's optimistic contract verbatim is the owner's instruction; a settings-page-only reload would diverge the two pages' behaviour (the stale-row tradeoff is accepted + documented instead).
- **Row restyle**: out of scope — the in-flight `restructure-settings-rows` change owns the `SettingDraft` rows (disjoint region; see sequencing in design D7).
- **Glossary**: NO new entries — judged per discipline: no term is introduced or renamed; the existing "Theme (server-backed)" GLOSSARY entry already defines the toggle + its `PUT /api/settings/theme` contract, and a close control is a standard affordance.

## Impact

- Affected specs: `settings` (ADDED: the header-controls requirement set; ADDED-only stacking — no promotion/archive).
- Affected code: `resources/js/pages/Settings.tsx` ONLY (the header region — new `ml-auto` group + imports of `useTheme` and the icons; the file already imports from `../lib/boardActions`/`../components/board`, so the import pattern is established). NO backend, registry, wire-type, or route change.
- Affected tests: `e2e/settings.spec.ts` (additive: the header-controls tests); cargo tests unaffected (client-only change — the suite still runs as a gate).
- Affected docs: none expected — `docs/AGENT_API.md` + `docs/parity-matrix.md` unchanged (zero API delta); root `README.md` + `docs/click-through-checklist.md`: verify they do not enumerate header internals (reword only if stale). `GLOSSARY.md`: no new entries (judgment above).
- Additive commits only; kanbyte contains NO LLM logic.
# Design

## Context

See proposal.md — Why. The settings header (`resources/js/pages/Settings.tsx` lines 623–636) is today entirely LEFT-aligned: the ← Board button (`router.visit('/')`, aria-label "Back to the board"), the h1 "Settings", the helper span ("Section panes · effective value + source · drafts save through the parity API"). No right-side element exists. The board header's right group (`Board.tsx` ~135–165) is the pattern source: an `ml-auto flex items-center gap-3` group holding the theme toggle THEN the gear (furthest right). `lib/theme`'s `useTheme()` hydrates from the applied `.dark` class and returns `{ theme, toggle }`; the toggle is optimistic (`applyTheme` flip + state) → `performAction('/api/settings/theme', PUT, error message)` through the shared action-toast channel → revert + surfaced error on failure. `Settings.tsx` ALREADY imports `performAction` (`../lib/boardActions`) + `ActionToasts` (`../components/board`) — the toast channel is live on this page; the builder adds `useTheme` (`../lib/theme`) + `XIcon`/`SunIcon`/`MoonIcon` (`../components/board/icons` — all exist: XIcon:107, SunIcon:141, MoonIcon:160; the file already imports from `../components/board/`, so the import pattern is established).

## Goals / Non-Goals

**Goals:** the owner's two top-right controls on /settings, mirroring the board's contract; ← Board + helper untouched; ZERO API surface delta.

**Non-Goals:** no board changes; no page reload after the toggle; no row restyle (the sibling `restructure-settings-rows` change owns the `SettingDraft` rows); no glossary entry (judgment in D7).

## D1 — Bundle decision

The close-x and the theme toggle are ONE change (`add-settings-header-controls`) per the owner's follow-up — both are settings-header top-right controls editing the SAME header JSX; splitting them would mean two specs rewriting the same region. The close-x standalone spec was never started — nothing folded in.

## D2 — The control group (placement, order, styling)

A new `<div className="ml-auto flex items-center gap-3">` appended inside the header `<header>` (after the helper span), holding, in PINNED order: (1) the theme toggle, (2) the close-x FURTHEST right — mirroring the board header's theme-then-gear order. Both buttons reuse the board's icon-button classes VERBATIM (`inline-flex h-7 w-7 items-center justify-center rounded text-zinc-500 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100`) and are real `<button type="button">` (keyboard-operable, like the board's gear + toggle). The left-side content (← Board, h1, helper span) is UNCHANGED. Collision check: at narrow widths the helper span may crowd the group — the builder verifies at common widths; if needed, the span may truncate (minimal styling, no behaviour change).

## D3 — Close-x (pinned)

`XIcon` — the project's existing icon vocabulary, NOT a raw "×" character (matches the gear's `GearIcon` treatment). `aria-label="Close settings"` + `title="Close settings"` — UNIQUE (the ← Board button keeps "Back to the board"; duplicate labels in one header would be an a11y anti-pattern) and names the action in place. `data-testid="settings-close"`. `onClick={() => router.visit('/')}` — IDENTICAL behaviour to the ← Board button, which stays in place unchanged.

## D4 — Theme toggle (board contract verbatim)

`const { theme, toggle } = useTheme()` (lib/theme — hydrated from the applied class; optimistic flip → `PUT /api/settings/theme` → revert + surfaced error on failure). Icon shows the TARGET: `{theme === 'dark' ? <SunIcon /> : <MoonIcon />}`. `aria-label` + `title` = `theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'`. `aria-pressed={theme === 'dark'}` (aria-pressed IS the dark state, as on the board). Plus `data-testid="settings-theme-toggle"` (a NEW element — additive; the board's own controls keep their current anchors). The board's toggle uses the same conditional strings — the two pages stay consistent (the owner's instruction).

## D5 — Coexistence with the Appearance theme row (accepted tradeoff)

The Appearance pane's `theme` row STAYS (owner's instruction) — the header toggle is ADDITIVE quick-access parity with the board, not a replacement. Accepted tradeoff (flagged for the reviewer): the row's effective-value display + draft initialize from the page prop at load; after a header toggle they can be briefly STALE — the header toggle does NOT reload (reusing the board's contract verbatim is the owner's instruction; a settings-only reload would diverge the two pages). The row refreshes on the next page load (or any pane save — the page reloads after save). A user who saves the stale draft writes the stale value back — the row's visible state is what gets saved, so the write is never silent or surprising.

## D6 — Zero API delta inventory

No backend change: the toggle reuses the EXISTING `PUT /api/settings/theme`; the close-x is pure client-side routing (`router.visit('/')`). No new endpoint/route/scope/event → `docs/parity-matrix.md`, `docs/AGENT_API.md`, `parity_matrix_coverage.rs` UNCHANGED. No wire-type change (no new field); no registry change. Cargo tests unaffected (client-only change) — the suite still runs as a gate.

## D7 — Tests, docs, sequencing

- **E2E** (additive, `e2e/settings.spec.ts` — match the existing patterns): (1) the right group renders — both controls visible in the header, close-x furthest right (DOM order / bounding box), ← Board still present unchanged; (2) close-x → board: click (and keyboard activation) lands on `/` (`waitForURL`), same as ← Board; (3) theme toggle: click → `page.waitForResponse` for `PUT /api/settings/theme` (the pattern at settings.spec.ts:122) + `aria-pressed` flips + the `html.dark` class flips (`applyTheme`). The failure-revert path is lib/theme's existing behaviour (board-side); not re-tested here.
- **Docs**: NONE expected — root `README.md` + `docs/click-through-checklist.md` row 29: verify they do not enumerate header internals (reword only if stale). **GLOSSARY: NO new entries** — judged per discipline: no term is introduced or renamed; the existing "Theme (server-backed)" entry already defines the toggle + its `PUT /api/settings/theme` contract, and a close control is a standard affordance (the owner's discipline hint).
- **Sequencing**: INDEPENDENT of `restructure-settings-rows` — disjoint regions (the header, lines 623–636, vs the `SettingDraft` rows, ~150–240); buildable in either order. If the builder queues both, row-layout first (its review landed first). Both stack ADDED-only on the landed `bd0e14a`.
# Design

## D1 — class-based dark via `@custom-variant`, not a rewrite

Tailwind v4 defaults `dark:` to `@media (prefers-color-scheme: dark)`. Redefining it in `app.css` as `@custom-variant dark (&:where(.dark, .dark *));` makes every existing `dark:` utility key off a `.dark` ancestor instead. The components already pair a light base with `dark:` variants, so toggling the class flips the whole board with zero component edits. This is the smallest, least-risky path to a manual theme.

## D2 — theme resolution order

`resolveInitialTheme()`: (1) `localStorage['kanbyte-theme']` if set to `light`/`dark`; (2) else `window.matchMedia('(prefers-color-scheme: dark)')` → `dark` if matched; (3) else `light`. `applyTheme` sets/removes `.dark` on `<html>` and writes the choice to localStorage (so an explicit toggle sticks across reloads and overrides the OS preference thereafter).

## D3 — FOUC avoidance

Applying the class only after React mounts flashes the wrong theme. A small inline `<script>` in the document head (rendered by the Inertia layout / `Head`) reads localStorage + the media query and sets `.dark` on `<html>` **before** the body paints. The `useTheme()` hook then hydrates from the already-applied class (single source of truth: the DOM + localStorage).

## D4 — the control

A header button in `Board.tsx` next to the KanByte title: sun icon when dark (click → light), moon when light (click → dark); `aria-label` + `title` describe the action; `aria-pressed` reflects the dark state. It calls `useTheme().toggle()`. The icon is added to `icons.tsx` (inline SVG, matching the existing icon style).

## D5 — no Rust / API surface

Theme is pure client state (localStorage). No endpoint, no event, no parity concern — the board's data path is untouched. `npm run types:check` + the Playwright suite (a theme-toggle click test is a natural addition, optional) are the gates.
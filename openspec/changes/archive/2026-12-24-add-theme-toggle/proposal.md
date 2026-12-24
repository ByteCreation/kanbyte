# Proposal

## Why

The board is styled for both themes already — every component carries a light base plus `dark:` variants (`bg-zinc-50 … dark:bg-zinc-950`) — but Tailwind v4's `dark:` variant keys off the OS `prefers-color-scheme` media query, so the user has no control: the board flips with the desktop theme and there is no way to pin light or dark. The user asked for an explicit light theme and a toggle between light and dark.

## What Changes

- **Class-based dark mode**: add `@custom-variant dark (&:where(.dark, .dark *));` to `resources/css/app.css` so `dark:` keys off a `.dark` class on `<html>` instead of the media query. No component restyling — the existing `dark:` variants now respond to the class.
- **Theme module** (`resources/js/lib/theme.ts`): `resolveInitialTheme()` (localStorage → `prefers-color-scheme` → light default), `applyTheme(theme)` (adds/removes `.dark` on `document.documentElement` + persists to localStorage), and a `useTheme()` hook (state + toggle + the resolved theme name).
- **FOUC-safe init**: a tiny blocking inline script (via the Inertia `Head`/layout) applies the stored theme before first paint, so there is no flash of the wrong theme on load.
- **Toggle control**: a light/dark button in the board header (`Board.tsx`) — sun/moon icon, `aria-label`, toggles via `useTheme()`.
- **Docs**: `GLOSSARY.md` (theme toggle term) if the board-ui spec delta warrants it.

Out of scope: a third "system/auto" mode beyond the initial `prefers-color-scheme` default (the toggle is light↔dark); per-component theme overrides; SSR-side theme (the inline script is client-side, pre-paint).

## Impact

- Affected specs: `board-ui` (new theme-toggle requirement). Stacked on `add-kanbyte-foundation`.
- Affected code: `resources/css/app.css`, new `resources/js/lib/theme.ts`, `resources/js/pages/Board.tsx` (header toggle + init), `resources/js/app.tsx` (if the inline init script lives at the root), `resources/js/components/board/icons.tsx` (sun/moon icon). Frontend-only — no Rust, no API.
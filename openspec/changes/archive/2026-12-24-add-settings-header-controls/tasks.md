# Tasks

## 1. Frontend — the header control group

- [x] 1.1 `resources/js/pages/Settings.tsx` — the HEADER region ONLY (lines ~623–636; do NOT touch the `SettingDraft` rows — the sibling `restructure-settings-rows` change owns those): append an `ml-auto flex items-center gap-3` group after the helper span holding (1) the theme toggle, (2) the close-x FURTHEST right (design D2). Close-x per D3: `XIcon`, `aria-label` + `title` "Close settings", `data-testid="settings-close"`, `onClick={() => router.visit('/')}` — the ← Board button stays UNCHANGED. Theme toggle per D4: `useTheme()` from `../lib/theme`; target icon (`theme === 'dark' ? <SunIcon /> : <MoonIcon />`); conditional `aria-label`/`title` ('Switch to light theme' / 'Switch to dark theme'); `aria-pressed={theme === 'dark'}`; `data-testid="settings-theme-toggle"`. Icon-button classes: the board's verbatim (D2). Imports: `XIcon`/`SunIcon`/`MoonIcon` from `../components/board/icons` (the file already imports `../components/board/ActionToasts` + `../lib/boardActions` — the pattern is established).
- [x] 1.2 `npm run types:check` + `npm run check` clean on owned files.

## 2. Tests

- [x] 2.1 `e2e/settings.spec.ts` — additive (design D7): the right group renders (both controls visible, close-x furthest right; ← Board unchanged); close-x click + keyboard activation → the board (URL `/`); theme toggle click → `PUT /api/settings/theme` (`page.waitForResponse`, the settings.spec.ts:122 pattern) + `aria-pressed` flip + the `html.dark` class flip. **THEME BASELINE RESTORE (reviewer correction):** the toggle test writes a db override — add the suite's idempotent clean-slate cleanup (`apiDelete(request, '/api/settings/theme')` before AND after, the pattern the theme tests use — settings.spec.ts :93/:137/:153; the enterable-keys test clears every override it drives). Optional but recommended (reviewer observation, builder's discretion): assert the PUT body carries the TARGET value ('dark'/'light') — a cheap pin on the optimistic write. The spawn-off guard stays UNTOUCHED.
- [x] 2.2 No cargo test changes expected (client-only change) — `cargo test --all` stays green as a gate.

## 3. Docs

- [x] 3.1 Verify root `README.md` + `docs/click-through-checklist.md` row 29 do not enumerate header internals — reword only if stale. NO change to `docs/AGENT_API.md` / `docs/parity-matrix.md` / `parity_matrix_coverage.rs` (zero API delta — design D6). `GLOSSARY.md`: NO new entries (judgment recorded in design D7).
- [x] 3.2 `openspec validate --all --strict` green across ALL changes (19/19 with both new changes' artifacts complete).

## 4. Close-out

- [x] 4.1 Full gates: `cargo fmt --check` · `cargo clippy --all-targets -D warnings` · `cargo test --all` · `npm run types:check` + `npm run check` · `npm run build` before Playwright (the e2e serves from `public/build`) · the Playwright suite green (spawn-off guard UNTOUCHED) · stray counts 0/0 before AND after. Changes left UNCOMMITTED for the parent to review + commit (additive); after landing, the parent rebuilds + redeploys dev :8000 (the HANDOFF restart pattern).
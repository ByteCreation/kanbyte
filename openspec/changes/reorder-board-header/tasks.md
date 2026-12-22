# Tasks

## 1. Header reorder (`resources/js/pages/Board.tsx`)

- [x] 1.1 Move the Live indicator + `NewBriefDialog` from the right cluster into the left group after the brand (`h1`); move the theme toggle + gear into an `ml-auto` right cluster (theme first, gear LAST = furthest right); keep `TagFilter` after New Brief; keep `flex flex-wrap items-center gap-4`; preserve every label/`aria-*`/`data-testid` verbatim (D2 — pure repositioning)

## 2. Regression guard + e2e

- [x] 2.1 `e2e/board.spec.ts`: one order assertion — header controls render brand → Live → New Brief → tag filter → theme → gear (DOM order or bounding-box x within the header)
- [x] 2.2 Confirm existing e2e stay green untouched (selectors are role/testid-based, position-independent)

## 3. Docs + gates

- [x] 3.1 `docs/click-through-checklist.md`: header-order note (control rows keep their endpoint mappings); parity matrix / AGENT_API / GLOSSARY untouched (no API delta); `openspec validate --all --strict` green

## 4. Close-out

- [x] 4.1 Done-checklist: order matches the owner's directive (KanByte, Live, + New Brief, All/tabs, right: theme + gear furthest right); `npm run types:check` + `npm run check` + full `cargo test` + Playwright green; additive commit; rebase note — `add-agent-registry` (queued) also touches Board.tsx (card-level, not header)
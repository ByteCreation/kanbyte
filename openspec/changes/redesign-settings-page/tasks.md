# Tasks

## 1. Server-side metadata (no new endpoint)

- [ ] 1.1 Settings registry: per-group `description` string carried on the existing `GET /api/settings` response (per-item or groups array — implementation's choice); missing description renders gracefully; unit tests for the field + absence

## 2. Settings shell (UI)

- [ ] 2.1 `resources/js/pages/Settings.tsx`: master-detail shell — vertical section nav (registry groups, registry order; active item visually distinct + `aria-current`; real buttons, focus-visible) + one pane per section (heading = group label, helper line = group description when present)
- [ ] 2.2 Draft-then-save editing per pane: fields render as editable drafts (input/select per type) from the start with source badge + validation + take-effect per item; footer Cancel (discard all drafts, no requests) + Save (one PUT per changed draft; per-field success/failure reporting; successful saves stand; failure toasts + draft stays); per-row Clear override kept (DELETE, shown only while source=db); secret rows locked valueless with the env note
- [ ] 2.3 Settings-local filter input above the nav: filters nav + pane contents by label/key/effective value (case-insensitive); sections without matches filtered from the nav while active; match highlighted
- [ ] 2.4 Keep: "← Board" affordance in the settings header; thin-client pattern (server-resolved props; reload after successful saves; shared toast channel); theme row in the Appearance section (server-backed; head script untouched)
- [ ] 2.5 `npm run types:check` + `npm run check` clean on owned files

## 3. E2E updates

- [ ] 3.1 `e2e/settings.spec.ts`: nav navigation + active state; draft edit → Save → per-key events + reload shows new values; Cancel discards; filter narrows nav/panes; secret row locked; Clear override path; keyboard operability (nav + drafts + footer buttons)
- [ ] 3.2 Dual-path contract legs UNCHANGED (same endpoints) — confirm the existing settings pilot still passes against the redesigned page's calls

## 4. Docs + gates

- [ ] 4.1 `docs/click-through-checklist.md` settings row (29) reworded for the shell/draft model (endpoint mapping unchanged); parity-matrix settings row wording reworded if needed (endpoints/scopes/events unchanged — coverage test stays green) — INCLUDING the reverse-coverage row's "settings page inline edit" phrasing → draft-then-save model (reviewer note: matrix prose must match the new UI, endpoints notwithstanding)
- [ ] 4.2 `GLOSSARY.md` add-only (settings shell, section pane, draft-then-save) if warranted; `openspec validate --all --strict` green
- [ ] 4.3 README settings mention updated if user-facing behavior changed

## 5. Close-out

- [ ] 5.1 Done-checklist vs the reference UI mapping: shell/nav/panes/drafts/filter/kept-invariants verified; full `cargo test` + Playwright green; additive commit
# Tasks

## 1. Review control → footer row (board-ui)

- [x] 1.1 `TicketCard.tsx`: move the Review `PromptDialog` into `data-slot="card-footer-controls"` (standard trigger styling — drop the link-style `triggerClassName`); renders on every non-Done card; Done cards render NO Review control (footer slot already suppressed on Done — verify nothing renders)
- [x] 1.2 Update the Done-card reading in the card comments + the checklist rows that describe "Review link under the summary / stays on Done"

## 2. Todo description edit control

- [x] 2.1 `TodoRow.tsx`: third popup option "Edit description…" on in-progress rows → textarea → `PATCH /api/todos/{todo_id}` with `{description}` (existing endpoint/event; shared toast channel; success reloads). Record-only/future/complete stay display-only; paused rows keep pause-icon-as-resume (no popup)
- [x] 2.2 Feature test: the PATCH endpoint already exists (`api_todos` suite) — add the UI-leg coverage: e2e description-edit click-through (edit → reload shows new text → `todo_description_updated` on History)

## 3. Artifact-row chevron (client-only)

- [x] 3.1 `TicketCard.tsx` artifact rows: render the wireframe's expand chevron; expansion shows full id/status/assigned-agent/untruncated description from the existing payload — no endpoint, no event; client-local expand state per row

## 4. Docs + parity discipline (same change — api-parity R3)

- [x] 4.1 `docs/parity-matrix.md`: Review row placement wording (R4 mapping + contract ids unchanged); `PATCH /api/todos/{todo_id}` row agent-API-only → dual; agent-API-only count updated
- [x] 4.2 `docs/click-through-checklist.md`: rows 6/21/22/26 reworded; new row for the description-edit control; Done-card row notes "no Review control"
- [x] 4.3 `docs/AGENT_API.md`: `PATCH /api/todos/{todo_id}` note → dual (board control + agent writes)
- [x] 4.4 `GLOSSARY.md` add-only: todo description edit control; artifact-row chevron (client-only rendering)
- [x] 4.5 `openspec validate --all --strict` green; E-gate coverage test green (no route delta)

## 5. E2E updates

- [x] 5.1 `e2e/controls.spec.ts`: review-slot selector → footer-row button assertions (row 21)
- [x] 5.2 `e2e/done-and-stall.spec.ts`: "Done-card Review refusal toasts" → "Done card renders no Review control" (rows 11/26/28)
- [x] 5.3 `e2e/todos.spec.ts`: description-edit leg (row 22 family); chevron expand/collapse click-through (no network)

## 6. Close-out

- [x] 6.1 Done-checklist vs the flow diagram + wireframe: Review footer button, description edit, chevron all verified; full `cargo test` + `npm run check` + Playwright green; additive commit
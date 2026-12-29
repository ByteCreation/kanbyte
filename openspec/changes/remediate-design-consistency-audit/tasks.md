# Tasks — remediate-design-consistency-audit

FRONTEND-ONLY (resources/js + e2e + the checklist doc) — ZERO src/ Rust, E-gate
OUT, cargo NOT required. Standing rules: no live agents as a side effect of any
test (Playwright spawn-off); strays 0/0 before AND after every run; no commits
(coder leaves changes uncommitted — the parent reviews, re-runs gates, commits).

## 1. Token conformance fixes (resources/js)

- [x] 1.1 `app.tsx:7` — the Inertia progress bar `color: '#F53003'` → the
  PRIMARY token's value (both themes; H1). Mechanism is the builder's call
  (runtime `--kb-primary` read vs. a shared constant — the observable is the
  token's computed value in both themes). No hardcoded hex remains in app.tsx.
- [x] 1.2 `Badge.tsx:21/:24` — the success tone (emerald) → the SUCCESS token
  tint family; the warning tone (raw amber) → the WARNING token tint family
  (both themes via the tokens — no `dark:` pairs on token colours). The
  neutral/muted tones stay the zinc base. The taxonomy (tones, BASE treatment,
  every testid) is UNCHANGED; update the tone comment block (the recorded D1
  "action surfaces" split is superseded by this remediation — record it).
- [x] 1.3 `Settings.tsx:118` — `MATCH_HIGHLIGHT` (raw amber-400/100 + `dark:`
  pair) → the warning tokens (border + soft background; the builder tunes the
  exact pair — the observable: warning-token colours, no raw palette, no
  `dark:` pair on token colours).
- [x] 1.4 `Setup.tsx:281/:370/:384` — the warning banners → the warning tokens
  (`bg-warning-soft` is value-identical in both themes; the text tones
  harmonize to `--kb-warning-text`). The `setup-model-warning` testid + every
  pin survive.
- [x] 1.5 `TodoRow.tsx:339` — `text-[9px]` → `text-[10px]` (the recorded scale
  floor; app.css:35-36).

## 2. E2E pins (additive — no existing pin breaks; verified: no raw-colour
## assertions exist)

- [x] 2.1 `design-system.spec.ts` — NEW legs: the progress bar's colour is the
  primary token's computed value in BOTH themes (trigger a page transition; the
  Inertia progress element carries the colour); the Badge success + warning
  tones render the token tint family's computed values in both themes (the
  source-badge + a warning-badge surface). Follow the existing token-colour
  pin pattern (:212/:230 — computed-style rgb equality per theme).
- [x] 2.2 Verify the surviving pins: `setup-model-warning` (testid), the
  badge testids/text legs, the settings filter legs (MATCH_HIGHLIGHT is
  class-only — no pin asserts its colours). No rework expected; confirm.

## 3. E2E hygiene — agent-registry.spec.ts (finding 6)

- [x] 3.1 Row-33 test (:216-233): reset `agent.default_assigned` (lenient
  `.catch()` — e.g. back to the pre-test value or a DELETE of the key) BEFORE
  the agent removal, so the registry + settings never carry a dangling
  reference. The settings-spec LENIENT restores stay as defense-in-depth
  (verified present at settings.spec.ts:602-620 — NO rework).
- [x] 3.2 Avatar-test residue (:108-153 — two seeded agents + assigned tickets,
  no cleanup): OPTIONAL cleanup (unassign → delete, lenient) — the builder's
  call (recorded: harmless to settings; the dangling chain is 3.1).

## 4. Checklist row 29 refresh (docs — owner: IN SCOPE)

- [x] 4.1 `docs/click-through-checklist.md:149` — full refresh per design.md's
  stale list: auto-save (§9 — no draft-then-save footer, no bar, no
  `settings-save`/`settings-cancel` testids — their absence is pinned at
  settings.spec.ts:1021-1022), in-place saves (no reload per change; source
  badge flips client-side), the theme select's optimistic path (§9.2), the
  per-field feedback + §10 lifecycle (green fades ~3s; red persists until the
  next save), the source-badge + Flush-config-cache mentions (HANDOFF
  :276-279), and the G4 column's current e2e legs (theme optimistic → file
  tier → server-rendered dark → clear; filter; partial-save failure → per-field
  indicator; keyboard operability; + the model-retry + fade legs). The row's
  capability references (add-settings-page; redesign-settings-page) + the
  Clear-override/source=file wording (d11d89e) stay.

## 5. ticket-content-edit — STAYS PARKED (no work)

- [x] 5.1 No spec, no code (HANDOFF :272-273 + archived D4 rationale; the audit
  found no design-consistency angle — design.md records the parking).

## 6. Gates

- [x] 6.1 `npm run types:check` + `npm run check` + `npm run build` clean
  (e2e serves from `public/build` — build before Playwright).
- [x] 6.2 Playwright spawn-off green (the new/updated legs, no regression);
  strays 0/0 before AND after; no live agents spawned (dev :8000 + live_spawn
  gate untouched; scheduler sweep OFF).
- [x] 6.3 `openspec validate --all --strict` green (19/19 — this change adds
  one change dir; the 3 known INFO lines are expected + pre-existing — 2×
  "Stage prompts settings section" MODIFIED-not-found (THIRD + FOURTH; the base
  is added to main by add-stage-prompt-files at promotion time) + 1× design-
  system "target spec does not exist; only ADDED allowed" (emitted by
  refine-settings-discoverability-and-legibility, the only change with a
  MODIFIED/RENAMED design-system delta; the capability base is unpromoted).
  This change's own design-system delta is ADDED-only → legal → silent).
- [x] 6.4 No GLOSSARY change (verified — nothing goes stale); no src/ touched
  (parity surface untouched; the E-gate stays green by absence).

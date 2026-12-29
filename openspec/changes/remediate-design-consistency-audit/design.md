# Design — remediate-design-consistency-audit

## The audit (methodology + sweep results)

The owner asked for an end-to-end frontend design-consistency audit against the
design-system baseline (`establish-design-system-and-ui-consistency`, landed
`a7bddbf` + `c38460b`). Sweeps run over the whole frontend (HEAD `e0905fb`,
working tree clean):

1. **Hardcoded hex** — `#[0-9a-fA-F]{3,8}` over all `resources/js` (tsx/ts/css):
   `app.tsx:7` (`#F53003` — R8), `BrandLogo.tsx:36` (`#191C1F`/`#E8E6E1` — the
   recorded D9 brand-ink exception), `Error.tsx:13` (a COMMENT recording the
   former hex — the page itself is tokenized: zinc base + explicit dark pair).
2. **rgb()/hsl() literals** — none outside app.css's token block.
3. **Named non-zinc palette classes** (`bg|text|border|...-(hue)-NNN`): five
   sites — `Badge.tsx:21` (emerald success), `Badge.tsx:24` (amber warning),
   `Settings.tsx:118` (MATCH_HIGHLIGHT amber), `Setup.tsx:281/:370` (amber
   banners), `Setup.tsx:384` (amber text). Zinc usage is the PRESERVED neutral
   base (legitimate).
4. **Arbitrary Tailwind bracket values** — `text-[9px]` (TodoRow.tsx:339 —
   OFF-SCALE: the recorded floor is `text-[10px]`/`[11px]`, app.css:35-36);
   `text-[10px]`/`[11px]` micro-meta (the RECORDED scale — legitimate, incl.
   the Badge primitive's own BASE); `h-[18px]` (the recorded D9 logo size);
   `max-w-24/28` (standard spacing — legitimate).
5. **Ad-hoc `<button>` outside `components/ui`** — six sites, classified:
   TodoRow status circles (:170 chevron — display; :186 edit — `bg-primary`
   token; :200 resume — `bg-warning` token; all FOCUS_RING + aria-label/
   expanded — compliant); ActionToasts (:51 — the sanctioned click-to-dismiss
   danger surface, FOCUS_RING — compliant); Setup skip (:423 — ghost-like link
   treatment, FOCUS_RING — reviewed, stand); Settings nav buttons (:1886 —
   ad-hoc but consistent: FOCUS_RING + `aria-current` + rounded control radius;
   nav ≠ action CTA — RECOMMENDATION: stand, flagged for the reviewer).
6. **Inline `style={{...}}` colours + `resources/views`** — none (clean).
7. **e2e pin audit** — NO pin asserts a raw palette colour: the only rgb pins
   are TOKEN colours (design-system.spec.ts:212 danger confirm fill, :230
   success text); `setup-model-warning` (setup.spec.ts:83) + the badge/highlight
   surfaces are testid/text pins. The remediation breaks no existing pin; NEW
   additive pins cover the changed surfaces.
8. **a11y** — every interactive element checked carries an accessible name +
   the system focus ring (no gaps found).

## Findings → fixes (the requirement + scenarios)

| # | Finding | Site | Fix |
|---|---------|------|-----|
| 1 | R8: progress bar hardcoded `#F53003` | app.tsx:7 | primary token, both themes (H1) |
| 2 | Badge success tone EMERALD (off-palette hue) + warning tone raw amber, `dark:` pairs | Badge.tsx:21/:24 | success/warning token tints; neutral/muted stay zinc; taxonomy + testids unchanged |
| 3 | Filter-match highlight raw amber + `dark:` pair | Settings.tsx:118 | warning tokens |
| 4 | Setup warning banners raw amber pairs | Setup.tsx:281/:370/:384 | warning tokens (`bg-warning-soft` is value-identical in both themes; text tones harmonize to `--kb-warning-text`) |
| 5 | `text-[9px]` off-scale | TodoRow.tsx:339 | normalize to `text-[10px]` |
| 6 | e2e hygiene: dangling `default_assigned` | agent-registry.spec.ts:216-233 | reset the pick before the agent removal (tasks §3) |
| 7 | checklist row 29 stale | docs/click-through-checklist.md:149 | full refresh (tasks §4) |

### Finding 2 — the recorded D1 split, adjudicated

Badge.tsx's comment records: "The soft tints are the established palette
treatments (standard Tailwind colours with explicit light + dark pairs — not
one-off hex); the five-role token system governs the ACTION surfaces." The audit
finds that split produces exactly the inconsistency the owner asked to remove:
the badge SUCCESS tone is EMERALD while the system's success role is GREEN (two
greys/greens in one product), and the raw-amber + `dark:`-pair mechanism is what
the token block exists to eliminate ("no `dark:` pairs on token colors" —
app.css:23). The design-system pin already says "Every UI element SHALL consume
the tokens (no ad-hoc or one-off colours)" — the fix ENFORCES that pin; it does
not reverse anything. The visual change (emerald → the green tint family) is the
point. GLOSSARY check: no entry pins the emerald tint (the "Stall badge" entry's
"amber" IS the warning token's hue — stands); no supersession note needed.

## Reviewed — no action (the record)

- **BrandLogo.tsx:36 hex** — the recorded D9 decision (normalize-brand
  §9/D9: "no ink token exists in app.css … the approved logo hexes are baked
  here as Tailwind arbitrary values driving `currentColor`"), owner-approved,
  brand ART (not UI chrome). Stands as a recorded exception; the requirement
  names it explicitly so the conformance pin doesn't read as a violation.
- **Error.tsx** — tokenized (zinc + dark pair; the comment records the former
  hex). Compliant.
- **TodoRow circles / ActionToasts / setup skip / Settings nav buttons** —
  see sweep item 5: compliant or reviewed-stand (nav buttons flagged for the
  reviewer; recommendation: stand — FOCUS_RING + aria-current + control radius;
  converting nav to the Button primitive would fight its variant vocabulary).
- **Micro-`text-[10px]`/`[11px]`** — the RECORDED scale (app.css:35-36); the
  Badge primitive's own BASE consumes it. Legitimate.
- **Zinc / `text-white` on token fills / `max-w-*`** — preserved base + standard
  utilities. Legitimate.
- **ticket-content-edit** (HANDOFF :272-273, archived D4 pushback) — STAYS
  PARKED: the audit found no design-consistency angle (the gap is functional —
  ticket content is the agents' authored output; the owner parked it as "spec
  only if the UX gap bites"). Noted, not specced.

## e2e hygiene (finding 6) — the precise chain

`agent-registry.spec.ts` row-33 (:155-238): adds an agent → edits → disables →
RE-ENABLES and sets `agent.default_assigned` to it via the select (:216-223,
"the pick fires its PUT IMMEDIATELY (§9…)") → then DELETES the agent (:225-233)
WITHOUT resetting the pick. The dangling `default_assigned` (pointing at a
deleted registry agent) makes later settings-spec baseline restores REFUSE
(422 — unknown agent) — which is why settings.spec.ts's cleanups are LENIENT
(:602-620: "a baseline value may no longer validate (an earlier spec's
agent.default_assigned can point at a DELETED registry agent — agent-registry.
spec.ts removes its agent after assigning it)"). The fix kills the chain at its
source: reset `default_assigned` (lenient `.catch()`) BEFORE the agent removal.
The settings-spec LENIENT restores stay as defense-in-depth (verified present —
no rework). Secondary residue (NOTED, optional): the avatar test (:108-153)
leaves its two seeded agents + assigned tickets (no cleanup) — harmless to
settings (the agents stay valid); cleanup is the builder's call.

## Checklist row 29 (finding 7) — the stale list

docs/click-through-checklist.md:149 (owner: full refresh IN SCOPE — HANDOFF's
"optional" is superseded):
- "master-detail shell + draft-then-save" → the shell + AUTO-SAVE (§9:
  immediate selects/toggles/theme, ~1s-debounced text).
- "the pane footer's Cancel discards all drafts … Save fires ONE PUT per changed
  field" → REMOVED mechanic (the bar is gone; `settings-save`/`settings-cancel`
  testids' ABSENCE is pinned, settings.spec.ts:1021-1022).
- "on partial failure … the failed field toasts + its draft stays" → per-field
  RED indicator carrying the API's message + value kept (§9.3) + §10 lifecycle
  (green fades ~3s; red persists until the next save).
- "successful saves reload (server is truth)" → IN-PLACE saves (no reload per
  change; the source badge flips client-side, §9).
- The theme select's optimistic path (§9.2) — missing.
- MISSING per HANDOFF :276-279: the source-badge rendering + the Flush-config-
  cache button mentions (the e2e suite covers both).
- Structural column: drop the removed `settings-save`/`settings-cancel` testids;
  refresh the G4 e2e references to the current legs (theme optimistic → file
  tier → server-rendered dark → clear; filter; partial-save failure → per-field
  indicator; keyboard operability; + the model-retry + fade legs).

## Decisions

1. **NEW ADDED-only change** (proposal's vehicle section): findings enforce the
   design-system pins + add never-covered surfaces (infra progress bar, docs,
   e2e); a fold would expand FIFTH's presentation-only scope + tangle with its
   queued F1 correction. Promotes AFTER establish-design-system.
2. **Frontend-only**: ZERO src/ (the audit forced no backend flag — the parity
   surface is untouched); E-gate OUT; cargo NOT required.
3. **Badge taxonomy unchanged**: tones (success/neutral/muted/warning), the
   treatment (rounded, uppercase, `text-[10px]`), and every testid stand — only
   the success/warning TINTS move onto the token families.
4. **The BrandLogo exception is named in the requirement** so the conformance
   pin reads correctly (brand art, recorded D9).
5. **Additive e2e only**: no existing pin breaks (verified); NEW pins cover the
   progress bar + badge tones (both themes) — the changed behaviours.
6. **No GLOSSARY change** (verified — nothing goes stale; add-only discipline
   untouched).
7. **Checklist + hygiene ride as tasks** (docs/test-infrastructure — no
   user-facing behaviour to pin in the spec delta; the conformance requirement
   carries the visual changes).

## Open items for the reviewer

- The Settings nav buttons (ad-hoc, FOCUS_RING + aria-current): recommendation
  STAND (nav ≠ action CTA) — confirm or direct conversion.
- The avatar-test residue (optional cleanup) — confirm the scope call (fix the
  dangling-default_assigned chain only; residue noted).
- The Badge visual change (emerald → green tint family) — the point of finding
  2; confirm the owner's "as consistent as possible" covers the hue shift.
- The progress-bar mechanism (runtime CSS-var read vs. a shared constant — the
  spec pins the OBSERVABLE: the primary token's value, both themes) — builder's
  call; flagged.

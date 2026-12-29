# Proposal — remediate-design-consistency-audit

## Why

OWNER directive (2026-12-29, verbatim): "go through the whole project and make
sure all the colour styles and other design aspects are as consistent as possible
— audit everything from the frontend point of view. The site looks much more
consistent since the last work, but do an end-to-end audit. Also there are known
cosmetic items: R8, agent-registry cleanup, checklist row-29 refresh. Plus your
own audit findings."

The design-system landing (`a7bddbf` + §9 correction `c38460b`) established the
semantic token system + the `ui/` primitive set; its "zero hardcoded hex" claim
covered the UI SURFACE (app.tsx is infrastructure — empty diff, HANDOFF R8).
This change is the END-TO-END AUDIT the owner asked for: a full frontend sweep
for design-system violations, capturing what the landing MISSED, plus the three
known cosmetic items from HANDOFF.

## What changes

FRONTEND-ONLY (resources/js + e2e + the checklist doc) — ZERO src/ Rust (the
audit forced no backend flag), E-gate OUT, cargo NOT required.

### Audit findings (the sweep — methodology + full findings in design.md)

Violations (fixed by this change):
1. **R8 — the Inertia progress bar** (`app.tsx:7`): hardcoded `#F53003` (not
   even a palette hue) → the primary token (H1 — visibility of system status),
   both themes. The HANDOFF-recorded follow-up candidate.
2. **Badge tones bypass the tokens** (`Badge.tsx:21/:24`): the success tone uses
   EMERALD — a hue OUTSIDE the five-role palette (the token system's success is
   GREEN) — and the warning tone uses raw amber, both with `dark:` pairs (the
   exact mechanism tokens exist to eliminate). The D1 comment records a scoping
   split ("the token system governs the action surfaces") — the audit finds that
   split leaves the badge language visually inconsistent with the system it
   tokenized. Tones move onto the success/warning token tints; neutral/muted
   stay the zinc base; the taxonomy (tones, treatment, testids) is unchanged.
3. **Settings filter-match highlight** (`Settings.tsx:118` `MATCH_HIGHLIGHT`):
   raw amber-400/100 + `dark:` pairs → the warning tokens.
4. **Setup wizard warning banners** (`Setup.tsx:281/:370/:384`): raw amber
   pairs → the warning tokens (`bg-warning-soft` IS amber-50/amber-950·40 —
   the backgrounds are value-identical; the text tones harmonize).
5. **Off-scale micro-typography** (`TodoRow.tsx:339`): `text-[9px]` — the
   recorded scale floor is `text-[10px]`/`[11px]` (app.css:35-36) → normalize.

Known cosmetic items (HANDOFF, captured here per the owner):
6. **agent-registry e2e hygiene** (`agent-registry.spec.ts:216-233`): the row-33
   test sets `agent.default_assigned` to its agent and then DELETES the agent
   without resetting the pick — a dangling reference that forces the
   settings-spec cleanups to be lenient (settings.spec.ts:607-610 records the
   consequence). Fix: reset `default_assigned` before the agent removal; the
   settings-spec LENIENT `.catch()` restores stay as defense-in-depth (already
   landed — verified).
7. **click-through-checklist row 29 refresh** (owner: IN SCOPE — HANDOFF's
   "optional" is superseded): the row still describes draft-then-save (footer
   Save/Cancel, "successful saves reload") — superseded by §9 (immediate/
   debounced auto-save, in-place saves, no bar) + §10 (per-field feedback with
   the fade/persist lifecycle); it lacks the source-badge + Flush-config-cache
   mentions (HANDOFF :276-279); its structural testid list carries the REMOVED
   `settings-save`/`settings-cancel` (their absence is pinned,
   settings.spec.ts:1021-1022); its G4 e2e references need the current legs.

### Reviewed — NO action (recorded in design.md)

- **BrandLogo hex** (`BrandLogo.tsx:36`): the recorded D9 brand-ink decision
  ("no ink token exists … the approved logo hexes are baked here") — a
  recorded, owner-approved brand-art exception, NOT an oversight. Stands.
- **Error page** (tokenized, both themes — compliant), **TodoRow status
  circles** (consume `bg-primary`/`bg-warning` tokens + FOCUS_RING + aria),
  **ActionToasts** (the sanctioned danger surface), the **setup skip button**
  (ghost-like link treatment + FOCUS_RING), the **settings nav buttons**
  (ad-hoc but consistent: FOCUS_RING + `aria-current`; nav ≠ action CTA —
  flagged for the reviewer, recommendation: stand), micro-`text-[10px]`/`[11px]`
  (the RECORDED scale), zinc usage (the preserved neutral base), `h-[18px]`
  (the recorded D9 logo size).
- **a11y sweep**: no gaps found — every interactive element checked carries an
  accessible name (aria-label / aria-current / sr-only text) + the system focus
  ring.
- **ticket-content-edit** (add-agent-registry D4 pushback, HANDOFF :272-273):
  STAYS PARKED — the audit found no design-consistency angle (the gap is
  functional, owner-parked: ticket content is the agents' authored output,
  archived D4 rationale). Noted, not specced.

## Vehicle — NEW ADDED-only change (not a fold)

Per the precedent ("fold ONLY when reversing pins the host change OWNS; a
genuinely-new concern gets a new dir"): the findings ENFORCE the design-system
pins ("Every UI element SHALL consume the tokens — no ad-hoc or one-off
colours" — the violations are breaches of that pin, not reversals of it) and
add surfaces the design-system delta never covered (the app.tsx progress bar is
infrastructure — its landing diff was empty; the checklist is docs; the e2e
hygiene is test infrastructure). A fold into `establish-design-system-and-ui-
consistency` would (a) expand its PRESENTATION-ONLY scope with docs + e2e
items, and (b) tangle with the F1 correction round already queued for its delta.
A new dir keeps one coherent lineage: the audit remediation ADDEDs conformance
requirements on the design-system capability, promoting AFTER
establish-design-system (its token requirements must land in main first — the
promotion note records this). ADDED-only stacking preserved (main untouched);
the design-system capability does not exist in main yet — ADDED requirements
are validator-legal without a main base (the established stacking pattern).

## Impact

- Affected spec: `design-system` (ONE ADDED requirement + 4 scenarios).
- Affected code: `resources/js/app.tsx`, `resources/js/components/ui/Badge.tsx`,
  `resources/js/pages/Settings.tsx` (MATCH_HIGHLIGHT only), `resources/js/pages/
  Setup.tsx` (banner tones only), `resources/js/components/board/TodoRow.tsx`
  (9px → 10px); `e2e/agent-registry.spec.ts` (hygiene); `docs/click-through-
  checklist.md` (row 29).
- No endpoint/scope/event/wire-shape change (parity surface untouched); no
  src/; no GLOSSARY change needed (verified: no entry pins the emerald badge
  tint — the "Stall badge" entry's "amber" is the WARNING token's hue, which
  stands; no entry pins the progress-bar colour).
- e2e: NO existing pin asserts a raw palette colour (verified — the only rgb
  pins are token colours, design-system.spec.ts:212/:230; `setup-model-warning`
  is a testid pin), so the remediation breaks nothing; NEW additive pins cover
  the changed surfaces (progress bar + badge tones, both themes).
- Promotes AFTER `establish-design-system-and-ui-consistency` (token system is
  the baseline); no dependency on later changes (the BrandLogo exception cites
  landed code D9). Promotion remains owner-gated — never unprompted.
